//! What is new to the owner in a work's item, defined once: the sections of its card that have a new version, and the
//! messages of its conversation that are unread. The item window's marks, the counts of the page and the places the
//! owner clears and marks read are all read from here, from the work's records alone (principle decide-purely).
//!
//! Only an item the owner follows has news. The two are told apart and counted apart:
//!
//! - A section of the item's card is new when a new version of it stands after the later of the latest place the owner
//!   cleared and the baseline of the follow that stands, and several new versions of one section are one section. A
//!   version with something in it is new whoever wrote it, a run or a person, except what the owner wrote on the page:
//!   it is the owner's own, and the engine keeps who wrote it (`Work::acted_for`). What a session wrote is new, and so
//!   is what a person wrote before who wrote it was kept. What the outside wrote is not new: it is the engine's own
//!   record of something that came from elsewhere. The item's standing (opened, done, cancelled, reopened or merged) is
//!   no section, and nor is a part the page shows of every work that the card names beside data: it has no versions. A
//!   new section also says the version of its block at the place the engine counts as read, so that the page can show
//!   only what changed in it since. The sections are the page's to show while the item is open; they are counted
//!   nowhere.
//! - A message of the conversation is unread until the owner reads it, one by one (crate `work`, module
//!   `conversation`): each old reply of a cell and each message addressed to the owner. The owner's own messages
//!   and exchanges between other participants never count. The owner reads remarks on a question with the question. A
//!   message of the talk stands at a place in the order of what happened to the work as every other entry does (crate
//!   `work`, module `talk`).

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound::{Excluded, Unbounded};

use decide::{BlockId, CellId, Heard, Records, Seq, SharedVec};
use flow::CardEntry;
use work::{Unreadable, Work};

use crate::Kept;
use crate::history::ListRead;

/// A section of the item's card that has a new version: a block of the card. `read` is the place of the entry that wrote
/// the version of the block the engine counts as read, the latest with something in it at or before the baseline: what
/// the section is compared with to find what changed in it. None where nothing is read (an item added followed and not
/// cleared) or the block had nothing then, and the whole section is new.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub block: BlockId,
    pub read: Option<Seq>,
}

/// What is new to the owner in a work's item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct News {
    /// Whether the item is followed: of one that is not, nothing is new.
    pub followed: bool,
    /// Each section of the item's card that is new, in the order the card names them.
    pub sections: Vec<Section>,
    /// Each unread message to the owner, in the order the work received it.
    pub unread: Vec<Heard>,
    /// The latest place the work has: clearing up to it clears what is new now, and leaves what is written after the
    /// owner looked.
    pub seen: Seq,
}

/// Who wrote a version of a block, as far as whether it is new goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    Run,
    /// The owner, on the owner's page: what the owner wrote is the owner's own and is not new to them.
    Owner,
    /// A person other than the owner, or one whose act was kept before who did it was kept.
    Person,
    Outside,
}

/// A version of a block, as far as what is new goes: the place that wrote it, who did, and whether it holds nothing.
struct Version {
    at: Seq,
    by: By,
    empty: bool,
}

/// The versions of the block, in the order they were written; `by_owner` says of a place whether the owner wrote what
/// stands there.
fn versions(records: &Records, block: &BlockId, by_owner: &dyn Fn(Seq) -> bool) -> Vec<Version> {
    let written = (records.written.iter())
        .filter(|written| &written.block == block)
        .map(|written| Version {
            at: written.at,
            by: match written.by {
                decide::Outsider::Person if by_owner(written.at) => By::Owner,
                decide::Outsider::Person => By::Person,
                decide::Outsider::Outside => By::Outside,
            },
            empty: written.empty,
        });
    let runs = (records.finished.iter()).flat_map(|finished| {
        (finished.writes.iter())
            .filter(|write| &write.block == block)
            .map(|write| Version {
                at: finished.at,
                by: By::Run,
                empty: write.empty,
            })
    });
    let mut all: Vec<Version> = written.chain(runs).collect();
    all.sort_by_key(|version| version.at);
    all
}

/// Whether the version written at this place is new to the owner, `outside` saying that it was written from outside the
/// work: the item is followed, the version stands after what the owner has read, and it is neither the outside's nor
/// one the owner wrote themself. The item window marks a version that is not as read.
pub fn is_new(work: &Work, at: Seq, outside: bool) -> bool {
    work.records.followed() && work.records.is_after_baseline(at) && !outside && !by_the_owner(work, at)
}

/// Whether the owner did the thing the entry at this place belongs to.
fn by_the_owner(work: &Work, at: Seq) -> bool {
    work.acted_for(at).is_some_and(|acted| acted.by == work::Actor::Owner)
}

/// The replies of the work, each by its block and the place of its version: of each of these cells' words blocks, a
/// version a run wrote with something in it after the first version written there from outside with something in it,
/// which is the owner's speaking to the cell: the engine writes the owner's words to a words block as the outside, whoever said them.
pub fn replies(records: &Records, words: &[BlockId]) -> Vec<(BlockId, Seq)> {
    let mut found = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for block in words.iter().filter(|block| seen.insert(*block)) {
        let spoken = (records.written.iter())
            .filter(|written| &written.block == block && !written.empty)
            .map(|written| written.at)
            .min();
        let Some(spoken) = spoken else {
            continue;
        };
        found.extend(
            (versions(records, block, &|_| false).into_iter())
                .filter(|version| version.by == By::Run && !version.empty && version.at > spoken)
                .map(|version| (block.clone(), version.at)),
        );
    }
    found
}

/// What is new to the owner: `card` is what the item's card shows of the work, `replies` the replies the work has
/// ([`replies`], or [`replies_of`] where the work's contents are known).
pub fn news(work: &Work, card: &[CardEntry], replies: &[(BlockId, Seq)]) -> News {
    let records = &work.records;
    let seen = Seq(work.tick().0.saturating_sub(1));
    if !records.followed() {
        return News {
            followed: false,
            sections: Vec::new(),
            unread: Vec::new(),
            seen,
        };
    }
    let after = |at: Seq| records.is_after_baseline(at);
    let by_owner = |at: Seq| by_the_owner(work, at);
    let mut sections = Vec::new();
    // Each datum the card draws, those of its sections included: a part the page shows of every work is no block of the
    // work, and has no versions to be new.
    for block in card.iter().flat_map(CardEntry::data) {
        let all = versions(records, block, &by_owner);
        let new = (all.iter())
            .any(|version| !version.empty && after(version.at) && !matches!(version.by, By::Outside | By::Owner));
        let section = Section {
            block: block.clone(),
            read: records.baseline().and_then(|baseline| {
                (all.iter())
                    .filter(|version| !version.empty && version.at <= baseline)
                    .map(|version| version.at)
                    .max()
            }),
        };
        if new && !sections.contains(&section) {
            sections.push(section);
        }
    }
    let replies = (replies.iter()).map(|(block, at)| Heard::Reply {
        block: block.clone(),
        at: *at,
    });
    let talk = (work.talked.iter())
        .filter(|message| message.to == work::talk::Who::Owner)
        .map(|message| Heard::Talk { n: message.n });
    let owner_said = work
        .talked
        .iter()
        .filter(|message| message.who == work::talk::Who::Owner)
        .map(|message| (message.to.clone(), message.at))
        .collect();
    let reading = work::conversation::Reading::of(work).with_owner_words(&owner_said);
    let mut unread: Vec<_> = replies.chain(talk).filter(|heard| !reading.is_read(heard)).collect();
    unread.sort_by_key(|message| work::conversation::place(work, message));
    News {
        followed: true,
        sections,
        unread,
        seen,
    }
}

/// The words block of each cell of the version of its flow the work is on and of those it was on before, as each version
/// declares it: a block is a cell's words by what the flow says of it, never by its name (principle
/// engine-knows-no-cell), and a work is read by the flow it ran on (principle the-past-as-it-ran).
pub fn words_of(kept: &Kept<'_>) -> Vec<BlockId> {
    let outlines = kept
        .on
        .outline()
        .into_iter()
        .chain(kept.passed.iter().map(|outline| &**outline));
    (outlines.flat_map(|outline| outline.cells.iter()))
        .filter_map(|cell| cell.words.as_ref().map(|words| words.block.clone()))
        .collect()
}

/// The versions of a cell's words that the cell has been told, each by its block and the place of its version: of each
/// cell's words block (`words` pairs a cell with its block), every version a person or the outside wrote (the owner's
/// words, which the engine writes as the outside) at or before the latest version any run of that cell was told of, at
/// its start or by its being put into its round ([`Records::told`]). A later version told includes the earlier, as the
/// words are given whole.
pub fn taken(records: &Records, words: &[(CellId, BlockId)]) -> Vec<(BlockId, Seq)> {
    let mut found = Vec::new();
    for (cell, block) in words {
        let told = (records.started.iter())
            .filter(|started| &started.cell == cell)
            .filter_map(|started| records.told(started, block, None))
            .max();
        let Some(told) = told else {
            continue;
        };
        found.extend(
            (records.written.iter())
                .filter(|written| &written.block == block && written.at <= told)
                .map(|written| (block.clone(), written.at)),
        );
    }
    found.sort();
    found.dedup();
    found
}

/// The versions of the work's cells' words that the cells have been told ([`taken`]): the cell of each words block is
/// found by what the flow versions the work was on say, as [`words_of`] finds the block.
pub fn taken_of(kept: &Kept<'_>) -> Vec<(BlockId, Seq)> {
    let outlines = kept
        .on
        .outline()
        .into_iter()
        .chain(kept.passed.iter().map(|outline| &**outline));
    let mut words: Vec<(CellId, BlockId)> = (outlines.flat_map(|outline| outline.cells.iter()))
        .filter_map(|cell| cell.words.as_ref().map(|words| (cell.id.clone(), words.block.clone())))
        .collect();
    words.sort();
    words.dedup();
    taken(&kept.work.records, &words)
}

/// What the item's card shows of the work: what the version of its flow the work is on names, or, of a work on none
/// kept, what the flow installed names.
pub fn card_of(kept: &Kept<'_>) -> Vec<CardEntry> {
    match kept.on.outline() {
        Some(outline) => outline.card.clone(),
        None => kept.flow.card.clone(),
    }
}

/// What a cell's answer says, out of what the engine wrote of it as a version of the cell's words: the version's content
/// is the answer put in the cell's `reply` text, `{reply}` standing where the answer does; a content that does not read
/// so is the answer whole.
fn answer<'a>(template: Option<&str>, content: &'a str) -> &'a str {
    let Some((before, after)) = template.and_then(|text| text.split_once("{reply}")) else {
        return content;
    };
    (content.strip_prefix(before))
        .and_then(|rest| rest.strip_suffix(after))
        // default: a content that does not read as the cell's reply text is the answer whole, as documented.
        .unwrap_or(content)
}

/// The replies of the work: those [`replies`] finds in its records, less each whose answer says nothing, as the item
/// window shows a cell's answer by what it says and leaves one that says nothing out of the talk.
pub fn replies_of(kept: &Kept<'_>) -> Result<Vec<(BlockId, Seq)>, Unreadable> {
    let outlines: Vec<&flow::Outline> = (kept.on.outline().into_iter())
        .chain(kept.passed.iter().map(|outline| &**outline))
        .collect();
    let template = |block: &BlockId| {
        (outlines.iter().flat_map(|outline| outline.cells.iter()))
            .filter_map(|cell| cell.words.as_ref().filter(|words| &words.block == block))
            .find_map(|words| words.writes.iter().find(|(name, _)| name == "reply"))
            .map(|(_, text)| text.as_str())
    };
    let mut said = Vec::new();
    for (block, at) in replies(&kept.work.records, &words_of(kept)) {
        let content = kept.work.content(&block, at)?;
        if content.is_some_and(|content| !answer(template(&block), &content).trim().is_empty()) {
            said.push((block, at));
        }
    }
    Ok(said)
}

/// Whether the part the page shows of every work, `part`, is new to the owner in the work's item, where `latest` is the
/// place of the latest thing of the work it shows: the item is followed, its card names the part, and that place stands
/// after what the owner has read. A part with nothing to show is new to none. What the work did is such a part, its
/// latest thing the latest doing of a run (`history::Detail::did`), and the page counts it as it counts a section.
pub fn part_is_new(work: &Work, card: &[CardEntry], part: flow::CardPart, latest: Option<Seq>) -> bool {
    let records = &work.records;
    records.followed()
        && card.contains(&CardEntry::Part(part))
        && latest.is_some_and(|at| records.is_after_baseline(at))
}

/// What is new to the owner in the work's item, read whole: what [`of_work`] reads from what the driver keeps is held to
/// it.
pub fn of_work_whole(kept: &Kept<'_>) -> Result<News, Unreadable> {
    Ok(news(kept.work, &card_of(kept), &replies_of(kept)?))
}

/// What is new to the owner in the work's item ([`news`]), read from what the driver keeps of the work's words
/// (`words`) and of its card (`card`) and from the records' index, so that what is read does not grow with the work:
/// a section is new where its block's latest version a run or a person but the owner wrote stands after the baseline;
/// and a message is asked whether it is read only where it may be unread: a reply after the follow's baseline, the
/// clears of everything and the owner's latest words to its cell, a message of the talk after the owner's latest
/// message there, and a message the owner marked unread.
pub fn of_work(kept: &Kept<'_>, words: &Words, card: &Card) -> News {
    let work = kept.work;
    let records = &work.records;
    let seen = Seq(work.tick().0.saturating_sub(1));
    if !records.followed() {
        return News {
            followed: false,
            sections: Vec::new(),
            unread: Vec::new(),
            seen,
        };
    }
    let baseline = records.baseline();
    let mut sections: Vec<Section> = Vec::new();
    for block in card_of(kept).iter().flat_map(CardEntry::data) {
        let new = (card.changed(block)).is_some_and(|at| baseline.is_none_or(|baseline| at > baseline));
        if !new || sections.iter().any(|section| section.block == *block) {
            continue;
        }
        sections.push(Section {
            block: block.clone(),
            read: baseline.and_then(|baseline| decide::latest_holding(records, block, baseline)),
        });
    }
    // What reads every message at or before a place: the follow's baseline and the clears of everything.
    let floor = (records.follow().and_then(|follow| follow.baseline)).max(records.cleared_through());
    let marked = records.marked_unread();
    let reading = work::conversation::Reading::of(work).with_owner_words(&words.owner_said);
    let mut unread = Vec::new();
    let mut blocks = words_of(kept);
    let mut seen_blocks = BTreeSet::new();
    blocks.retain(|block| seen_blocks.insert(block.clone()));
    for block in &blocks {
        let Some(said) = words.of(block) else {
            continue;
        };
        // The owner's latest words to the cell read every reply before them.
        let spoken = records.spoken(block);
        let first = said
            .replies
            .partition_point(|at| floor.is_some_and(|floor| *at <= floor) || spoken.is_some_and(|spoken| *at < spoken));
        let mut asked: BTreeSet<Seq> = said.replies[first..].iter().copied().collect();
        asked.extend(marked.iter().filter_map(|heard| match heard {
            Heard::Reply { block: of, at } if of == block && said.is_reply(*at) => Some(*at),
            _ => None,
        }));
        unread.extend(
            (asked.into_iter())
                .map(|at| Heard::Reply {
                    block: block.clone(),
                    at,
                })
                .filter(|heard| !reading.is_read(heard)),
        );
    }
    // Only a later word to the sender reads a message. Search the unread suffix for each
    // correspondent, then add any individual marks made after the owner's last word.
    let mut asked = BTreeSet::new();
    for (role, incoming) in &words.incoming {
        let through = floor.max(words.owner_said.get(role).copied());
        let first = incoming.partition_point(|(at, _)| Some(*at) <= through);
        asked.extend(incoming[first..].iter().map(|(_, n)| *n));
    }
    asked.extend(marked.iter().filter_map(|heard| match heard {
        Heard::Talk { n } if work::talk::message(work, *n).is_some_and(|m| m.to == work::talk::Who::Owner) => Some(*n),
        _ => None,
    }));
    unread.extend(
        (asked.into_iter())
            .map(|n| Heard::Talk { n })
            .filter(|heard| !reading.is_read(heard)),
    );
    unread.sort_by_key(|message| work::conversation::place(work, message));
    News {
        followed: true,
        sections,
        unread,
        seen,
    }
}

/// What the driver keeps of the words blocks of a work as its records grow, so that a page of a cell's words, and the
/// versions a page shows, are told what is said of them without reading the work whole: of each words block of the
/// version the work is on and of those it was on before ([`words_of`]), its replies ([`replies_of`]), its messages, and
/// the latest version any run of its cell was told of ([`taken_of`]). Caught up with the entries added; started over
/// where the tally is (`by`), where a list it read does not go on from where it read it, where an entry added stands
/// at or before the latest place read, and where what the outlines declare of the words changes, as a reopen onto the
/// installed version keeps the blocks while a reply text may differ.
#[derive(Clone, Debug, Default)]
pub struct Words {
    key: Option<WordsKey>,
    written: ListRead,
    finished: ListRead,
    started: ListRead,
    put_in: ListRead,
    talked: ListRead,
    owner_said: BTreeMap<work::talk::Who, Seq>,
    incoming: BTreeMap<work::talk::Who, Vec<(Seq, u64)>>,
    /// For each role, how far its answers cover the owner's numbered messages.
    pub answered_by: BTreeMap<String, u64>,
    /// Imported owner messages have their original place and a version in the line's queue.
    carried: BTreeMap<Seq, (BlockId, Seq)>,
    /// Of each line's owner messages, the latest version the line's replies to the owner cover: the latest the run of
    /// each reply had been given as it sent it ([`engine::spoken::replied_through`]).
    pub answered_owner_messages: BTreeMap<BlockId, Seq>,
    /// Highest owner message covered by a committed architect call on this item.
    /// The batch bounds its answer by what that call was given.
    pub(crate) architect_answered: u64,
    /// The latest place of the entries read: an entry added at or before it would change what was worked out before
    /// it, so the words are read again from the first.
    latest: Option<Seq>,
    /// The runs a version was put in to before they started, as records at fault may hold: the start of each reads
    /// what was put in to it before.
    unstarted: BTreeSet<decide::RunId>,
    blocks: BTreeMap<BlockId, Said>,
    /// The versions of each block that the flow at the write identifies as ordinary stored text.
    readable: BTreeMap<BlockId, SharedVec<Seq>>,
}

/// What a keeping of a work's words was read by: the tally's key, and what the outlines declare of each words block.
#[derive(Clone, Debug, PartialEq, Eq)]
struct WordsKey {
    by: (Option<String>, usize),
    declared: BTreeMap<BlockId, Declared>,
}

/// What the outlines a work was and is on declare of one words block, named as the records name it through the
/// renumberings: the cells whose words it is, the reply text of the latest outline that names it as `replies_of` takes
/// it, and whether any of those outlines wrote it from outside as the owner's words, so that an old owner's message
/// stays the owner's once the version the work is on carries messages another way.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Declared {
    cells: BTreeSet<CellId>,
    reply: Option<String>,
    owners: bool,
    /// Flow assignments whose outline puts this block in a cell's conversation.
    conversation_from: BTreeSet<Seq>,
}

/// What is kept of one words block of a work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    /// The place of the first version a person or the outside wrote with something in it: a run's version after it is
    /// a reply.
    spoken: Option<Seq>,
    /// Its replies, in the order of their places ([`replies_of`]).
    pub replies: Vec<Seq>,
    /// Its messages, in the order of their places: its replies, and each version the owner wrote with something in it,
    /// as the page of a cell's words counts them.
    pub messages: Vec<Seq>,
    /// The latest version any run of its cell was told of ([`taken`]): a version a person or the outside wrote at or
    /// before it is taken.
    pub told: Option<Seq>,
    /// The owner's words with something in them, in the order of their places.
    owners: Vec<Seq>,
    /// The owner's words each reply answers, by the places of both: of the owner's words the run that wrote the reply
    /// was told of, the latest, where it stands after the words the replies before it answered. A reply of a run told of
    /// no words not answered yet answers none.
    replies_to: BTreeMap<Seq, Seq>,
    /// The latest of the owner's words a reply answers so far.
    replied_to: Option<Seq>,
    answered_basis: Option<Seq>,
    answered_hooks: BTreeSet<Seq>,
}

impl Said {
    /// Whether the version at this place is a reply, found by halving.
    pub fn is_reply(&self, at: Seq) -> bool {
        self.replies.binary_search(&at).is_ok()
    }

    /// Whether a version a person or the outside wrote at this place was taken by its cell ([`taken`]).
    pub fn takes(&self, at: Seq) -> bool {
        self.told.is_some_and(|told| at <= told)
    }

    /// The place of the owner's words the reply at this place answers; none where it answers none, or is no reply.
    pub fn replies_to(&self, reply: Seq) -> Option<Seq> {
        self.replies_to.get(&reply).copied()
    }
}

impl Words {
    /// The number of earlier messages from all the old cell dialogues.
    pub fn earlier_messages(&self, before: Option<Seq>) -> usize {
        self.blocks
            .values()
            .map(|said| said.messages.partition_point(|at| before.is_none_or(|end| *at < end)))
            .sum()
    }

    /// A carried owner message keeps its identity and is answered through its queue.
    pub fn carried(&self, at: Seq) -> Option<&(BlockId, Seq)> {
        self.carried.get(&at)
    }

    pub fn answered_words(&self, block: &BlockId, at: Seq) -> bool {
        if let Some((queue, version)) = self.carried(at) {
            return self
                .answered_owner_messages
                .get(queue)
                .is_some_and(|covered| covered >= version);
        }
        self.of(block)
            .is_some_and(|said| said.answered_basis >= Some(at) || said.answered_hooks.contains(&at))
    }

    /// What is kept of the words block, where it is one.
    pub fn of(&self, block: &BlockId) -> Option<&Said> {
        self.blocks.get(block)
    }

    /// Blocks with readable text and their version places, starting after the given block.
    pub fn readable_blocks(&self, after: Option<&BlockId>) -> impl Iterator<Item = (&BlockId, &SharedVec<Seq>)> {
        // default: a directory with no cursor starts at the first block.
        let from = after.map_or(Unbounded, Excluded);
        self.readable.range((from, Unbounded))
    }

    /// The places of the block's accessible stored versions, in write order.
    pub fn readable_versions(&self, block: &BlockId) -> Option<&SharedVec<Seq>> {
        self.readable.get(block)
    }

    /// The words of the work kept, read whole, its tally read by `by`: what one caught up from nothing holds.
    pub fn whole(kept: &Kept<'_>, by: (Option<&str>, usize)) -> Result<Words, Unreadable> {
        let mut words = Words::default();
        words.catch_up(kept, by)?;
        Ok(words)
    }

    /// Catches up with the entries the work kept added since the words were last read, `by` being its tally's key;
    /// starts over where the key, a list read or what the outlines declare of the words differs, or where an entry
    /// added stands at or before the latest place read. Where a text it reads cannot be read, what was kept is let go,
    /// so that the next catch-up reads the words from the first entry.
    pub fn catch_up(&mut self, kept: &Kept<'_>, by: (Option<&str>, usize)) -> Result<(), Unreadable> {
        let read = self.catch_up_read(kept, by);
        if read.is_err() {
            *self = Words::default();
        }
        read
    }

    fn catch_up_read(&mut self, kept: &Kept<'_>, by: (Option<&str>, usize)) -> Result<(), Unreadable> {
        let key = WordsKey {
            by: (by.0.map(str::to_string), by.1),
            declared: declared(kept),
        };
        let r = &kept.work.records;
        let goes_on = self.key.as_ref() == Some(&key)
            && self.written.goes_on(&r.written, |e| e.at)
            && self.finished.goes_on(&r.finished, |e| e.at)
            && self.started.goes_on(&r.started, |e| e.at)
            && self.put_in.goes_on(&r.put_in, |e| e.at)
            && self.talked.goes_on(&kept.work.talked, |e| e.at);
        if !goes_on {
            *self = Words::anew(key.clone());
        }
        if !self.read(kept)? {
            *self = Words::anew(key);
            let anew = self.read(kept)?;
            debug_assert!(
                anew,
                "words read from the first entry have nothing read before to be out of order with"
            );
        }
        Ok(())
    }

    /// Words read by this key that have read nothing yet: each words block it declares, with nothing said.
    fn anew(key: WordsKey) -> Words {
        Words {
            blocks: (key.declared.keys())
                .map(|block| (block.clone(), Said::default()))
                .collect(),
            key: Some(key),
            ..Words::default()
        }
    }

    /// Reads the entries added since the words were last read; false, reading nothing, where one of them stands at or
    /// before the latest place read before.
    fn read(&mut self, kept: &Kept<'_>) -> Result<bool, Unreadable> {
        let Some(key) = &self.key else {
            return Ok(true);
        };
        let work = kept.work;
        let r = &work.records;
        let (written, finished, started, put_in) = (
            r.written.after(self.written.len),
            r.finished.after(self.finished.len),
            r.started.after(self.started.len),
            r.put_in.after(self.put_in.len),
        );
        let talked = work.talked.after(self.talked.len);
        let places = (written.iter().map(|e| e.at))
            .chain(talked.iter().map(|e| e.at))
            .chain(finished.iter().map(|e| e.at))
            .chain(started.iter().map(|e| e.at))
            .chain(put_in.iter().map(|e| e.at));
        let mut latest = self.latest;
        for at in places {
            if self.latest.is_some_and(|read| at <= read) {
                return Ok(false);
            }
            latest = latest.max(Some(at));
        }
        // A message's version names the message, but for those the move to line delivery carried, which name an earlier
        // place ([`crate::conversation::carry_owner_messages`]): only a work whose first version had no messages has
        // those, so that of any other no version is read for it.
        let carried = (kept.passed.first()).is_some_and(|first| !crate::conversation::has_messages(first));
        // Writes in the order of their places, a person's or the outside's first at one place.
        let mut writes: Vec<(Seq, WordsWrite)> = Vec::new();
        for (k, w) in written.iter().enumerate() {
            if carried
                && kept.from(&w.block) == Some(flow::CONVERSATION)
                && let Some(original) = engine::spoken::earlier_place(work, &w.block, w.at)?
            {
                self.carried.insert(original, (w.block.clone(), w.at));
            }
            writes.push((w.at, WordsWrite::Written(k)));
        }
        for (k, f) in finished.iter().enumerate() {
            for j in 0..f.writes.len() {
                writes.push((f.at, WordsWrite::Run(k, j)));
            }
        }
        writes.sort();
        for (at, write) in writes {
            let block = match write {
                WordsWrite::Written(k) => &written[k].block,
                WordsWrite::Run(k, j) => &finished[k].writes[j].block,
            };
            let assignment = work.flows.partition_point(|flow| flow.at < at).checked_sub(1);
            if let Some(flow) = assignment.and_then(|index| work.flows.get(index))
                && flow.version.is_some()
                && kept.on.outline().is_some()
                && key
                    .declared
                    .get(block)
                    .is_none_or(|declared| !declared.conversation_from.contains(&flow.at))
                && work.contents.contains_key(&(block.clone(), at))
            {
                let readable = self.readable.entry(block.clone()).or_default();
                if readable.last() != Some(&at) {
                    readable.push(at);
                }
            }
            match write {
                WordsWrite::Written(k) => {
                    let w = &written[k];
                    let (Some(said), Some(declared)) = (self.blocks.get_mut(&w.block), key.declared.get(&w.block))
                    else {
                        continue;
                    };
                    if w.empty {
                        continue;
                    }
                    // default: the first version with something in it is where the owner first spoke.
                    said.spoken = Some(said.spoken.map_or(at, |spoken| spoken.min(at)));
                    // The owner wrote it: a person, or the outside as the owner's words.
                    if w.by == decide::Outsider::Person || declared.owners {
                        said.messages.push(at);
                        said.owners.push(at);
                    }
                }
                WordsWrite::Run(k, j) => {
                    let w = &finished[k].writes[j];
                    let (Some(said), Some(declared)) = (self.blocks.get_mut(&w.block), key.declared.get(&w.block))
                    else {
                        continue;
                    };
                    let after = said.spoken.is_some_and(|spoken| spoken < at);
                    let content = work.content(&w.block, at)?;
                    let says =
                        content.is_some_and(|content| !answer(declared.reply.as_deref(), &content).trim().is_empty());
                    if after && !w.empty && says {
                        if let Some(start) = r.started_of(finished[k].run)
                            && finished[k]
                                .dealt_with
                                .as_ref()
                                .is_none_or(|blocks| blocks.contains(&w.block))
                        {
                            if let Some(&Some(basis)) = start.basis.get(&w.block) {
                                said.answered_basis = said.answered_basis.max(Some(basis));
                            }
                            for put in r.put_in_of(start.run) {
                                if put.block == w.block && put.at < at {
                                    said.answered_hooks.insert(put.version);
                                }
                            }
                        }
                        said.replies.push(at);
                        said.messages.push(at);
                        // The latest of the owner's words the run was told of before it finished, if the replies before
                        // this one did not answer it.
                        let told =
                            (r.started_of(finished[k].run)).and_then(|started| r.told(started, &w.block, Some(at)));
                        let before = said.owners.partition_point(|owner| Some(*owner) <= told);
                        let answered = before.checked_sub(1).map(|i| said.owners[i]);
                        if let Some(owner) = answered.filter(|owner| said.replied_to.is_none_or(|was| *owner > was)) {
                            said.replies_to.insert(at, owner);
                            said.replied_to = Some(owner);
                        }
                    }
                }
            }
        }
        // What each words cell's runs were told: what each start began from, and each version put in to a run since.
        let of_cell = |cell: &CellId| {
            (key.declared.iter())
                .filter(|(_, declared)| declared.cells.contains(cell))
                .map(|(block, _)| block)
                .collect::<Vec<_>>()
        };
        for s in started {
            let put_before = self.unstarted.remove(&s.run);
            for block in of_cell(&s.cell) {
                let began = s.basis.get(block).copied().flatten();
                // A run a version was put in to before it started is told that version as well.
                let told = match put_before {
                    true => began.max(r.run_told(s.run, block)),
                    false => began,
                };
                if let Some(said) = self.blocks.get_mut(block) {
                    said.told = said.told.max(told);
                }
            }
        }
        for p in put_in {
            // A version put in to a run not started yet, as records at fault may hold, is read with the run's start.
            let Some(started) = r.started_of(p.run) else {
                self.unstarted.insert(p.run);
                continue;
            };
            if of_cell(&started.cell).contains(&&p.block)
                && let Some(said) = self.blocks.get_mut(&p.block)
            {
                said.told = said.told.max(Some(p.version));
            }
        }
        for message in talked {
            if message.who == work::talk::Who::Owner {
                self.owner_said.insert(message.to.clone(), message.at);
            } else if message.to == work::talk::Who::Owner {
                let through = self.answered_by.entry(message.who.name().to_owned()).or_default();
                *through = (*through).max(message.after);
                // A line's reply covers the latest of its owner messages the run that sent it had been given.
                if let work::talk::Who::Line(_) = &message.who
                    && let Some(work::Actor::Line { run, .. }) = work.acted_for(message.at).map(|a| &a.by)
                    && let Some(start) = r.started_of(*run)
                    && let Some(queue) = kept.flow.flow.line_input(&start.cell, true)
                    && let Some(version) = r.told(start, queue, Some(message.at))
                {
                    let covered = self.answered_owner_messages.entry(queue.clone()).or_insert(version);
                    *covered = (*covered).max(version);
                }
                if message.who == work::talk::Who::Architect
                    && message.after > self.architect_answered
                    && matches!(
                        work.acted_for(message.at).map(|a| &a.by),
                        Some(work::Actor::Architect { .. })
                    )
                {
                    self.architect_answered = message.after;
                }
                self.incoming
                    .entry(message.who.clone())
                    .or_default()
                    .push((message.at, message.n));
            }
        }
        self.talked = ListRead::of(&work.talked, |e| e.at);
        self.written = ListRead::of(&r.written, |e| e.at);
        self.finished = ListRead::of(&r.finished, |e| e.at);
        self.started = ListRead::of(&r.started, |e| e.at);
        self.put_in = ListRead::of(&r.put_in, |e| e.at);
        self.latest = latest;
        Ok(true)
    }
}

/// What the driver keeps of the blocks the work's item's card shows as the work's records grow, so that what is new on
/// the card is told without reading every version of its blocks: of each, the place of its latest version a run or a
/// person but the owner wrote with something in it, which is new to the owner where it stands after the baseline
/// ([`news`]). Caught up with the entries added; started over where the tally is (`by`), where a list it read does not
/// go on from where it read it, where an entry added stands at or before the latest place read, and where the card
/// shows other blocks.
#[derive(Clone, Debug, Default)]
pub struct Card {
    key: Option<CardKey>,
    written: ListRead,
    finished: ListRead,
    /// The latest place of the entries read.
    latest: Option<Seq>,
    blocks: BTreeMap<BlockId, Option<Seq>>,
}

/// What a keeping of a work's card was read by: the tally's key, and the blocks the card shows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CardKey {
    by: (Option<String>, usize),
    blocks: BTreeSet<BlockId>,
}

impl Card {
    /// The place of the latest version of the block a run or a person but the owner wrote with something in it; none
    /// where it has none, or the card shows no such block.
    pub fn changed(&self, block: &BlockId) -> Option<Seq> {
        self.blocks.get(block).copied().flatten()
    }

    /// The card of the work kept, read whole, its tally read by `by`: what one caught up from nothing holds.
    pub fn whole(kept: &Kept<'_>, by: (Option<&str>, usize)) -> Card {
        let mut card = Card::default();
        card.catch_up(kept, by);
        card
    }

    /// Catches up with the entries the work kept added since the card was last read, `by` being its tally's key;
    /// starts over where the key, a list read or the blocks the card shows differ, or where an entry added stands at or
    /// before the latest place read.
    pub fn catch_up(&mut self, kept: &Kept<'_>, by: (Option<&str>, usize)) {
        let key = CardKey {
            by: (by.0.map(str::to_string), by.1),
            blocks: (card_of(kept).iter()).flat_map(CardEntry::data).cloned().collect(),
        };
        let r = &kept.work.records;
        let goes_on = self.key.as_ref() == Some(&key)
            && self.written.goes_on(&r.written, |e| e.at)
            && self.finished.goes_on(&r.finished, |e| e.at);
        if !goes_on {
            *self = Card::anew(key.clone());
        }
        if !self.read(kept) {
            *self = Card::anew(key);
            let anew = self.read(kept);
            debug_assert!(
                anew,
                "a card read from the first entry has nothing read before to be out of order with"
            );
        }
    }

    /// A card read by this key that has read nothing yet: each block it shows, with no version.
    fn anew(key: CardKey) -> Card {
        Card {
            blocks: key.blocks.iter().map(|block| (block.clone(), None)).collect(),
            key: Some(key),
            ..Card::default()
        }
    }

    /// Reads the entries added since the card was last read; false, reading nothing, where one of them stands at or
    /// before the latest place read before.
    fn read(&mut self, kept: &Kept<'_>) -> bool {
        let work = kept.work;
        let r = &work.records;
        let (written, finished) = (r.written.after(self.written.len), r.finished.after(self.finished.len));
        let places = (written.iter().map(|e| e.at)).chain(finished.iter().map(|e| e.at));
        let mut latest = self.latest;
        for at in places {
            if self.latest.is_some_and(|read| at <= read) {
                return false;
            }
            latest = latest.max(Some(at));
        }
        // A person's version is new but where the owner wrote it on the page; the outside's never is.
        for w in written {
            if !w.empty
                && w.by == decide::Outsider::Person
                && !by_the_owner(work, w.at)
                && let Some(changed) = self.blocks.get_mut(&w.block)
            {
                *changed = (*changed).max(Some(w.at));
            }
        }
        for f in finished {
            for w in &f.writes {
                if !w.empty
                    && let Some(changed) = self.blocks.get_mut(&w.block)
                {
                    *changed = (*changed).max(Some(f.at));
                }
            }
        }
        self.written = ListRead::of(&r.written, |e| e.at);
        self.finished = ListRead::of(&r.finished, |e| e.at);
        self.latest = latest;
        true
    }
}

/// A write of a words block, as a keeping of the words reads it: a person's or the outside's, by its position among the
/// writes added, or a run's, by its finish's position among the finishes added and the write's within it. At one place a
/// person's or the outside's comes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum WordsWrite {
    Written(usize),
    Run(usize, usize),
}

/// What the outlines the work kept was and is on declare of each words block ([`Declared`]).
fn declared(kept: &Kept<'_>) -> BTreeMap<BlockId, Declared> {
    let mut out: BTreeMap<BlockId, Declared> = BTreeMap::new();
    let Some(now) = kept.on.outline() else { return out };
    let mut assignments = kept.work.flows.back().filter(|flow| flow.version.is_some());
    for outline in std::iter::once(now).chain(kept.passed.iter().rev().map(|o| &**o)) {
        let assignment = assignments.next();
        let reading = flow::reading(now, outline.earlier_ids.len());
        for cell in &outline.cells {
            let Some(words) = &cell.words else { continue };
            let block = reading.block(&words.block);
            let declared = out.entry(block).or_insert_with(|| Declared {
                cells: BTreeSet::new(),
                reply: None,
                owners: false,
                conversation_from: BTreeSet::new(),
            });
            if let Some(flow) = assignment {
                declared.conversation_from.insert(flow.at);
            }
            declared.owners |= outline
                .from
                .get(&words.block)
                .is_some_and(|source| source == flow::WORDS);
            declared.cells.insert(reading.cell(&cell.id));
            if declared.reply.is_none() {
                declared.reply = (words.writes.iter())
                    .find(|(name, _)| name == "reply")
                    .map(|(_, text)| text.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    //! What is new to the owner in a work's item, on histories made by hand: who follows, what a change counts as, what
    //! an area is and what a clear leaves. Each case would give another list of areas were the rule it names broken.

    use decide::{Cleared, Finished, Follow, FollowCause, Outsider, Reach, ReadMark, RunId, Write, Written};
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use flow::{Compiled, Has, Source, compile};
    use store::{First, Item, ItemNumber, WorkHead, WorkNumber};
    use work::Time;

    use super::*;

    fn block(name: &str) -> BlockId {
        BlockId::from(name)
    }

    /// A person wrote the block at this place, with this much in it.
    fn person(work: &mut Work, name: &str, at: u64, empty: bool) {
        work.records.push_written(Written {
            block: block(name),
            by: Outsider::Person,
            matters: true,
            value: None,
            empty,
            said_to: None,
            exchange: None,
            at: Seq(at),
        });
    }

    /// The owner's words to a cell, as the engine writes them: to the cell's words block, from outside the work.
    fn spoken(work: &mut Work, name: &str, at: u64, empty: bool) {
        work.records.push_written(Written {
            block: block(name),
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty,
            said_to: None,
            exchange: None,
            at: Seq(at),
        });
    }

    /// A run wrote the block, with this much in it.
    fn run(work: &mut Work, name: &str, at: u64, empty: bool) {
        work.records.push_finished(Finished {
            run: RunId(at),
            at: Seq(at),
            writes: vec![Write {
                block: block(name),
                meaning_unchanged: false,
                value: None,
                empty,
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
    }

    fn follow(work: &mut Work, at: u64, followed: bool, cause: FollowCause, baseline: Option<u64>) {
        work.records.push_follows(Follow {
            at: Seq(at),
            followed,
            cause,
            baseline: baseline.map(Seq),
        });
    }

    /// The owner cleared the sections of the card up to this place, as the engine writes a clear now.
    fn clear(work: &mut Work, at: u64, upto: u64) {
        work.records.push_clears(Cleared {
            at: Seq(at),
            upto: Seq(upto),
            reach: Reach::Sections,
        });
    }

    /// A clear of everything, as one kept before the conversation was read message by message reads.
    fn clear_everything(work: &mut Work, at: u64, upto: u64) {
        work.records.push_clears(Cleared {
            at: Seq(at),
            upto: Seq(upto),
            reach: Reach::Everything,
        });
    }

    /// The owner marked the message read or unread at this place.
    fn mark(work: &mut Work, at: u64, of: Heard, read: bool) {
        work.records.push_read_marks(ReadMark { at: Seq(at), of, read });
    }

    /// The talk's next message, said at this place by this side.
    fn talked(work: &mut Work, at: u64, who: work::talk::Who) {
        let n = work::talk::latest(work) + 1;
        work.talked.push(work::Talked {
            at: Seq(at),
            n,
            to: if who == work::talk::Who::Owner {
                work::talk::Who::Architect
            } else {
                work::talk::Who::Owner
            },
            who,
            after: 0,
            text: format!("message {n}"),
            question: None,
        });
    }

    /// What is new in the work kept, read from its words and its card kept whole as the driver keeps them, held to the
    /// whole reading.
    fn news_kept(kept: &Kept<'_>) -> News {
        let by = (kept.on.version(), kept.work.readings.len());
        let news = of_work(kept, &Words::whole(kept, by).expect("held"), &Card::whole(kept, by));
        assert_eq!(
            news,
            of_work_whole(kept).expect("held"),
            "what is new, read from what is kept, is what the whole reading gives"
        );
        news
    }

    fn card() -> Vec<CardEntry> {
        vec![datum("background"), datum("plan_owner")]
    }

    fn datum(name: &str) -> CardEntry {
        CardEntry::Datum(block(name))
    }

    fn words() -> Vec<BlockId> {
        vec![block("r1_words")]
    }

    /// What is new in these records, the replies being those the records say and the work not ended.
    fn news_of(work: &Work) -> News {
        news(work, &card(), &replies(&work.records, &words()))
    }

    fn sections(news: &News) -> Vec<&str> {
        (news.sections.iter()).map(|section| section.block.as_str()).collect()
    }

    fn reply(block_name: &str, at: u64) -> Heard {
        Heard::Reply {
            block: block(block_name),
            at: Seq(at),
        }
    }

    #[test]
    fn an_item_that_is_not_followed_has_no_news_however_much_a_run_wrote() {
        let mut work = Work::default();
        run(&mut work, "plan_owner", 5, false);
        let news = news_of(&work);
        assert_eq!(
            news,
            News {
                followed: false,
                sections: Vec::new(),
                unread: Vec::new(),
                seen: Seq(5)
            }
        );
        assert!(
            !is_new(&work, Seq(5), false),
            "a version of an item not followed is new"
        );
        // Followed, the same version is new, and unfollowed again the item shows nothing.
        follow(&mut work, 6, true, FollowCause::Asked { why: None }, None);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
        follow(&mut work, 7, false, FollowCause::Asked { why: None }, None);
        assert!(news_of(&work).sections.is_empty());
    }

    // A part the page shows of every work, named on the card beside data, is no section: it has no versions, and it is
    // skipped as a part, not looked up as a block. Fails where a version of a block that bears the part's name makes a
    // section of it.
    #[test]
    fn a_part_of_every_work_on_the_card_is_no_section() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "@talk", 2, false);
        run(&mut work, "plan_owner", 3, false);
        let card = [CardEntry::Part(flow::CardPart::Talk), datum("plan_owner")];
        let found = news(&work, &card, &[]);
        assert_eq!(sections(&found), ["plan_owner"]);
    }

    // A part the card names is new where the item is followed and the latest thing it shows stands after what the owner
    // read, as a section is: what the work did, by its latest doing. It is new to none where the card does not name it,
    // the item is not followed, nothing is shown yet, or the owner cleared past it. Fails where the part is counted new
    // of a card that does not show it, or stays new after the owner read it.
    #[test]
    fn a_part_the_card_names_is_new_where_its_latest_thing_stands_after_what_the_owner_read() {
        let did = flow::CardPart::Did;
        let card = [CardEntry::Part(did), datum("plan_owner")];
        let mut work = Work::default();
        run(&mut work, "plan_owner", 3, false);
        assert!(
            !part_is_new(&work, &card, did, Some(Seq(3))),
            "new of an item not followed"
        );
        follow(&mut work, 4, true, FollowCause::Asked { why: None }, Some(2));
        assert!(part_is_new(&work, &card, did, Some(Seq(3))));
        assert!(!part_is_new(&work, &card, did, None), "new with nothing to show");
        assert!(
            !part_is_new(&work, &[datum("plan_owner")], did, Some(Seq(3))),
            "new of a card that shows it not"
        );
        clear(&mut work, 5, 4);
        assert!(
            !part_is_new(&work, &card, did, Some(Seq(3))),
            "new after the owner cleared past it"
        );
        assert!(part_is_new(&work, &card, did, Some(Seq(6))));
    }

    // Each datum a section of the card draws is a section of what is new, as a datum the card names by itself is, and
    // in the card's order. Fails where a datum drawn in a section is never new, or the section's title is taken for a
    // block.
    #[test]
    fn each_datum_a_section_of_the_card_draws_is_new_as_a_datum_named_by_itself_is() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "Policy", 2, false);
        run(&mut work, "plan_owner", 3, false);
        run(&mut work, "background", 4, false);
        let card = [
            CardEntry::Section(flow::CardSection {
                title: "Policy".to_string(),
                data: vec![block("plan_owner"), block("background")],
                folded: false,
            }),
            datum("notes"),
        ];
        let found = news(&work, &card, &[]);
        assert_eq!(sections(&found), ["plan_owner", "background"]);
    }

    #[test]
    fn an_item_added_followed_is_all_new_and_a_later_follow_starts_from_itself() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        person(&mut work, "background", 2, false);
        run(&mut work, "plan_owner", 5, false);
        assert_eq!(
            news_of(&work).sections,
            [
                Section {
                    block: block("background"),
                    read: None,
                },
                Section {
                    block: block("plan_owner"),
                    read: None,
                },
            ],
            "the background a person wrote and what a run wrote"
        );
        // Unfollowed and followed again by someone's asking, what stands before it is read: the follow's baseline is its
        // own place.
        follow(&mut work, 6, false, FollowCause::Asked { why: None }, None);
        follow(&mut work, 7, true, FollowCause::Asked { why: None }, Some(7));
        assert!(news_of(&work).sections.is_empty());
        run(&mut work, "plan_owner", 8, false);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
    }

    /// The owner wrote the block at this place on their page: a person wrote it, and the work keeps that it was the owner.
    fn owner_wrote(work: &mut Work, name: &str, at: u64) {
        person(work, name, at, false);
        work.moments.push(work::Moment {
            from: Seq(at),
            at: work::Time(0),
            launch: None,
            applied: None,
        });
        work.acted.insert(Seq(at), work::Acted::by(work::Actor::Owner));
    }

    // What the owner wrote on the page is the owner's own and is not new, in the count of areas and in the mark of the
    // version; what a session wrote is new, as is what a person wrote before who did it was kept. Fails where who wrote
    // it is not told apart, as it was not.
    #[test]
    fn what_the_owner_wrote_on_the_page_is_not_new_and_what_a_session_wrote_is() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        owner_wrote(&mut work, "background", 2);
        assert!(news_of(&work).sections.is_empty());
        assert!(!is_new(&work, Seq(2), false));
        person(&mut work, "plan_owner", 3, false);
        work.moments.push(work::Moment {
            from: Seq(3),
            at: work::Time(0),
            launch: None,
            applied: None,
        });
        work.acted
            .insert(Seq(3), work::Acted::by(work::Actor::Session("architect".to_string())));
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
        assert!(is_new(&work, Seq(3), false));
        // A person's version kept with no actor is new, as it was before who wrote it was kept.
        person(&mut work, "background", 4, false);
        assert_eq!(sections(&news_of(&work)), ["background", "plan_owner"]);
    }

    #[test]
    fn a_version_a_run_or_a_person_wrote_is_new_and_one_the_outside_wrote_is_not() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        // What the outside wrote is not new, as the engine's own record of something that came from elsewhere.
        spoken(&mut work, "plan_owner", 4, false);
        assert!(news_of(&work).sections.is_empty());
        assert!(!is_new(&work, Seq(4), true));
        // A person's version kept with no actor is new, whoever it was.
        person(&mut work, "background", 5, false);
        assert_eq!(sections(&news_of(&work)), ["background"]);
        assert!(is_new(&work, Seq(5), false));
        assert!(!is_new(&work, Seq(1), false), "a version before the baseline is read");
        assert!(is_new(&work, Seq(6), false));
    }

    #[test]
    fn several_new_versions_of_a_section_are_one_area_and_a_version_with_nothing_in_it_is_none() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        run(&mut work, "plan_owner", 3, true);
        person(&mut work, "plan_owner", 4, false);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
        run(&mut work, "plan_owner", 5, false);
        run(&mut work, "plan_owner", 6, false);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
        let mut empty = Work::default();
        follow(&mut empty, 1, true, FollowCause::Asked { why: None }, Some(1));
        run(&mut empty, "plan_owner", 3, true);
        assert!(news_of(&empty).sections.is_empty());
    }

    /// The version each new section of the news says is read, by the section's block.
    fn read_versions(news: &News) -> Vec<(&str, Option<u64>)> {
        (news.sections.iter())
            .map(|section| (section.block.as_str(), section.read.map(|at| at.0)))
            .collect()
    }

    // Reference: #589 as the owner settled it (`compare-with`, option 1): a new section is compared with its version at
    // the place the engine counts as read, the later of the latest clear and the follow's baseline, and whole where
    // nothing is read or the block had nothing then.
    #[test]
    fn a_section_says_no_version_read_where_the_item_is_added_followed_and_nothing_is_cleared() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "plan_owner", 3, false);
        assert_eq!(read_versions(&news_of(&work)), [("plan_owner", None)]);
    }

    #[test]
    fn a_section_says_the_version_at_a_follows_baseline_and_none_where_it_was_born_after_it() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "plan_owner", 3, false);
        // A follow asked for later begins from its own place, which reads what stands before it.
        follow(&mut work, 4, false, FollowCause::Asked { why: None }, None);
        follow(&mut work, 5, true, FollowCause::Asked { why: None }, Some(5));
        run(&mut work, "plan_owner", 6, false);
        run(&mut work, "background", 7, false);
        assert_eq!(
            read_versions(&news_of(&work)),
            [("background", None), ("plan_owner", Some(3))]
        );
    }

    #[test]
    fn a_section_says_the_latest_version_with_something_in_it_at_or_before_the_clear() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "plan_owner", 2, false);
        run(&mut work, "plan_owner", 3, false);
        // A version with nothing in it is no version the owner read.
        person(&mut work, "background", 4, false);
        run(&mut work, "plan_owner", 5, true);
        clear(&mut work, 6, 5);
        // Written after the clear, which are new and are not what the owner read.
        run(&mut work, "plan_owner", 7, false);
        run(&mut work, "plan_owner", 8, false);
        run(&mut work, "background", 9, false);
        assert_eq!(
            read_versions(&news_of(&work)),
            [("background", Some(4)), ("plan_owner", Some(3))]
        );
        // A section the block had nothing in before the clear is new whole.
        let mut late = Work::default();
        follow(&mut late, 1, true, FollowCause::Added, None);
        clear(&mut late, 2, 1);
        run(&mut late, "plan_owner", 3, false);
        assert_eq!(read_versions(&news_of(&late)), [("plan_owner", None)]);
    }

    #[test]
    fn a_section_says_the_version_at_a_follows_baseline_later_than_the_clear_and_not_the_one_at_the_clear() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "plan_owner", 2, false);
        clear(&mut work, 3, 2);
        run(&mut work, "plan_owner", 4, false);
        // The item is let go and followed again from a place after the version the owner did not clear: what stands
        // before the follow is read, so the version at the follow's baseline is the one read, not the one at the clear.
        follow(&mut work, 5, false, FollowCause::Asked { why: None }, None);
        follow(&mut work, 6, true, FollowCause::Asked { why: None }, Some(6));
        run(&mut work, "plan_owner", 7, false);
        assert_eq!(read_versions(&news_of(&work)), [("plan_owner", Some(4))]);
    }

    #[test]
    fn a_version_the_outside_wrote_can_be_the_one_read() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        spoken(&mut work, "plan_owner", 2, false);
        clear(&mut work, 3, 2);
        run(&mut work, "plan_owner", 4, false);
        assert_eq!(read_versions(&news_of(&work)), [("plan_owner", Some(2))]);
    }

    #[test]
    fn a_block_the_card_does_not_show_is_no_section() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        run(&mut work, "other", 3, false);
        assert!(news_of(&work).sections.is_empty());
    }

    #[test]
    fn a_reply_is_a_cells_version_with_something_in_it_after_the_owner_spoke_to_the_cell() {
        let mut work = Work::default();
        // A version the cell wrote before the owner spoke is no reply to anything.
        run(&mut work, "r1_words", 2, false);
        assert!(replies(&work.records, &words()).is_empty());
        spoken(&mut work, "r1_words", 3, false);
        // The owner's own words are no reply, and a reply with nothing in it is none.
        run(&mut work, "r1_words", 4, true);
        assert!(replies(&work.records, &words()).is_empty());
        run(&mut work, "r1_words", 5, false);
        assert_eq!(replies(&work.records, &words()), vec![(block("r1_words"), Seq(5))]);
    }

    #[test]
    fn each_new_reply_is_unread_and_a_clear_of_the_sections_leaves_it_so() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        spoken(&mut work, "r1_words", 3, false);
        run(&mut work, "r1_words", 5, false);
        run(&mut work, "r1_words", 7, false);
        assert_eq!(news_of(&work).unread, [reply("r1_words", 5), reply("r1_words", 7)]);
        clear(&mut work, 8, 7);
        assert_eq!(
            news_of(&work).unread,
            [reply("r1_words", 5), reply("r1_words", 7)],
            "a clear of the sections reads no message"
        );
        run(&mut work, "r1_words", 9, false);
        assert_eq!(
            news_of(&work).unread,
            [reply("r1_words", 5), reply("r1_words", 7), reply("r1_words", 9)]
        );
    }

    // Reference: principle one-count-of-what-waits and the module's own words: the architect's remark on a question is
    // no area of what is new, the question it is on being what the owner is to see; its place is one the owner's clear
    // covers as any other. Fails where a remark counts as new in a followed item, or where the place cleared up to
    // leaves it out.
    #[test]
    fn a_remark_of_the_architect_is_no_area_and_is_covered_by_a_clear() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        work.remarks.push(work::Remark {
            reservation: None,
            awaits: None,
            at: Seq(4),
            question: "scope".to_string(),
            version: Seq(2),
            text: "Take 1.".to_string(),
        });
        let news = news_of(&work);
        assert_eq!(news.sections, [], "a remark is new to the owner");
        assert_eq!(news.unread, [], "a remark is a message to read");
        assert_eq!(news.seen, Seq(4));
    }

    #[test]
    fn unread_replies_and_item_messages_keep_the_order_in_which_they_arrived() {
        use work::talk::Who as Side;
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        spoken(&mut work, "r1_words", 2, false);
        talked(&mut work, 3, Side::Architect);
        run(&mut work, "r1_words", 4, false);
        talked(&mut work, 5, Side::Architect);
        assert_eq!(
            news_of(&work).unread,
            [Heard::Talk { n: 1 }, reply("r1_words", 4), Heard::Talk { n: 2 }]
        );
    }

    // References to a different recipient neither read the architect's words nor make a
    // bystander's messages unread. Exercise the same incremental read as the page.
    #[test]
    fn the_owners_words_read_only_the_corresponding_senders_messages() {
        use work::talk::Who::{Architect, Line, Owner};
        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        let by = (on.version(), 0);
        let mut words = Words::whole(&kept_of(&flow, &on, &work, &item, &head), by).expect("held");
        let engineer = Line("engineer".to_string());
        for (who, to, unread) in [
            (Architect, Owner, vec![1]),
            (engineer.clone(), Owner, vec![1, 2]),
            (Architect, engineer.clone(), vec![1, 2]),
            (Owner, engineer, vec![1]),
            (Owner, Architect, vec![]),
        ] {
            let n = work::talk::latest(&work) + 1;
            work.talked.push(work::Talked {
                at: Seq(n + 1),
                n,
                who,
                to,
                after: n - 1,
                text: format!("Message {n}"),
                question: None,
            });
            let kept = kept_of(&flow, &on, &work, &item, &head);
            words.catch_up(&kept, by).expect("held");
            let found = of_work(&kept, &words, &Card::whole(&kept, by));
            assert_eq!(found, of_work_whole(&kept).expect("held"));
            assert_eq!(
                found.unread,
                unread.into_iter().map(|n| Heard::Talk { n }).collect::<Vec<_>>()
            );
        }
    }

    // Reference: #556 as the owner settled it: a new message of the architect in the item's talk, an answer or a question
    // alike, is one area of what is new in a followed item, and the owner's clear clears it with the rest; what the owner
    // said there is not new to them. Fails where the owner's own message counts, where two of the architect's are one
    // area, where a message the owner cleared or one before the follow counts, or where an item not followed has any.
    #[test]
    fn each_message_of_the_architect_in_the_talk_is_unread_and_the_owners_own_is_none() {
        use work::talk::Who as Side;
        let mut work = Work::default();
        talked(&mut work, 1, Side::Architect);
        assert!(news_of(&work).unread.is_empty(), "an item not followed has news");
        follow(&mut work, 2, true, FollowCause::Asked { why: None }, Some(2));
        talked(&mut work, 3, Side::Owner);
        assert!(
            news_of(&work).unread.is_empty(),
            "the owner's own words, or the architect's before the follow, are unread"
        );
        talked(&mut work, 4, Side::Architect);
        talked(&mut work, 5, Side::Architect);
        assert_eq!(news_of(&work).unread, [Heard::Talk { n: 3 }, Heard::Talk { n: 4 }]);
        // The latest place is the talk's latest message, and a clear of the sections up to it reads no message.
        let seen = news_of(&work).seen;
        assert_eq!(seen, Seq(5), "the latest place is the talk's latest message");
        clear(&mut work, 6, seen.0);
        assert_eq!(news_of(&work).unread, [Heard::Talk { n: 3 }, Heard::Talk { n: 4 }]);
        // A later reply comes after both messages. A section is no message.
        spoken(&mut work, "r1_words", 8, false);
        run(&mut work, "r1_words", 9, false);
        run(&mut work, "plan_owner", 10, false);
        let news = news_of(&work);
        assert_eq!(
            news.unread,
            [Heard::Talk { n: 3 }, Heard::Talk { n: 4 }, reply("r1_words", 9)]
        );
        assert_eq!(sections(&news), ["plan_owner"]);
    }

    // Reference: the owner's choices of #696 (background, points 1, 3 and 4): a message is unread by default, a mark sets
    // it read or unread whichever it stood as, and the latest of the entries that bear on it decides. Fails where a mark
    // on a message that the follow's baseline or a clear of everything reads is ignored, where the mark is not the
    // latest that counts, or where the owner's words do not read what stood before them.
    #[test]
    fn a_message_is_unread_until_marked_and_a_mark_later_than_what_reads_it_decides() {
        use work::talk::Who as Side;
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        talked(&mut work, 2, Side::Architect);
        let talk = Heard::Talk { n: 1 };
        assert_eq!(
            news_of(&work).unread,
            std::slice::from_ref(&talk),
            "a new message is unread"
        );
        mark(&mut work, 3, talk.clone(), true);
        assert!(news_of(&work).unread.is_empty(), "marked read");
        mark(&mut work, 4, talk.clone(), false);
        assert_eq!(
            news_of(&work).unread,
            std::slice::from_ref(&talk),
            "marked unread again"
        );
        // What stood before the follow's baseline is read, and a mark made after it still sets it unread.
        follow(&mut work, 5, false, FollowCause::Asked { why: None }, None);
        follow(&mut work, 6, true, FollowCause::Asked { why: None }, Some(6));
        assert!(news_of(&work).unread.is_empty(), "before the baseline is read");
        mark(&mut work, 7, talk.clone(), false);
        assert_eq!(news_of(&work).unread, std::slice::from_ref(&talk));
        // A clear of everything, as one kept before reads it, reads what stood before it; a mark after it decides.
        clear_everything(&mut work, 8, 7);
        assert!(news_of(&work).unread.is_empty(), "read by a clear of everything");
        mark(&mut work, 9, talk.clone(), false);
        assert_eq!(news_of(&work).unread, [talk]);
    }

    #[test]
    fn the_owners_words_read_what_stood_before_them_and_only_of_the_side_they_were_said_to() {
        use work::talk::Who as Side;
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        spoken(&mut work, "r1_words", 2, false);
        run(&mut work, "r1_words", 3, false);
        talked(&mut work, 4, Side::Architect);
        let (replied, said) = (reply("r1_words", 3), Heard::Talk { n: 1 });
        assert_eq!(news_of(&work).unread, [replied.clone(), said.clone()]);
        // Words to the architect read the architect's messages and no cell's reply.
        talked(&mut work, 5, Side::Owner);
        assert_eq!(news_of(&work).unread, std::slice::from_ref(&replied));
        // Marked unread after them, a message stays so, until the owner speaks again.
        mark(&mut work, 6, said.clone(), false);
        assert_eq!(news_of(&work).unread, [replied.clone(), said.clone()]);
        talked(&mut work, 7, Side::Owner);
        assert_eq!(news_of(&work).unread, std::slice::from_ref(&replied));
        // Words to the cell read its replies, which came before them, and not what the architect said.
        talked(&mut work, 8, Side::Architect);
        spoken(&mut work, "r1_words", 9, false);
        assert_eq!(news_of(&work).unread, [Heard::Talk { n: 4 }]);
        // A reply after them is unread; words with nothing in them read nothing.
        run(&mut work, "r1_words", 10, false);
        spoken(&mut work, "r1_words", 11, true);
        assert_eq!(news_of(&work).unread, [Heard::Talk { n: 4 }, reply("r1_words", 10)]);
    }

    #[test]
    fn a_message_of_an_item_not_followed_is_unread_to_none() {
        use work::talk::Who as Side;
        let mut work = Work::default();
        talked(&mut work, 1, Side::Architect);
        assert!(news_of(&work).unread.is_empty());
        assert!(!work::conversation::is_unread(&work, &Heard::Talk { n: 1 }));
        follow(&mut work, 2, true, FollowCause::Added, None);
        assert!(work::conversation::is_unread(&work, &Heard::Talk { n: 1 }));
    }

    #[test]
    fn a_clear_to_what_was_seen_leaves_what_was_written_after_it_new() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        run(&mut work, "plan_owner", 5, false);
        let seen = news_of(&work).seen;
        assert_eq!(seen, Seq(5), "the latest place the work has");
        run(&mut work, "plan_owner", 6, false);
        // The owner clears what the page showed, which stands before the version written since.
        clear(&mut work, 7, seen.0);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
        let seen = news_of(&work).seen;
        clear(&mut work, 8, seen.0);
        assert!(news_of(&work).sections.is_empty());
    }

    #[test]
    fn the_standing_of_an_item_is_no_area_whether_it_is_opened_cancelled_reopened_or_merged() {
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Added, None);
        // A cancel that stands, and then the reopen of it.
        work.records.push_cancels(Seq(3));
        assert!(work.records.cancelled().is_some(), "the cancel stands");
        let cancelled = news_of(&work);
        assert!(cancelled.followed, "ending does not unfollow");
        assert!(
            cancelled.sections.is_empty(),
            "a cancel is an area: {:?}",
            cancelled.sections
        );
        work.records.push_reopens(Seq(4));
        assert!(work.records.cancelled().is_none(), "the reopen ends the cancel");
        assert!(news_of(&work).sections.is_empty(), "a reopen is an area");
        // A merge is marked by the run that ended the work, which wrote no block of the card.
        run(&mut work, "merged", 6, false);
        let news = news_of(&work);
        assert!(news.followed, "ending does not unfollow");
        assert!(news.sections.is_empty(), "{:?}", news.sections);
        // What is written to the card after them is an area, as it is without them.
        run(&mut work, "plan_owner", 7, false);
        assert_eq!(sections(&news_of(&work)), ["plan_owner"]);
    }

    #[test]
    fn an_upgraded_follow_shows_what_stands_after_its_baseline_and_not_what_stands_before_it() {
        let mut work = Work::default();
        person(&mut work, "background", 1, false);
        spoken(&mut work, "r1_words", 2, false);
        run(&mut work, "r1_words", 4, false);
        person(&mut work, "plan_owner", 5, false);
        follow(&mut work, 9, true, FollowCause::Upgraded, Some(3));
        let news = news_of(&work);
        assert_eq!(
            sections(&news),
            ["plan_owner"],
            "the section written after the baseline"
        );
        assert_eq!(news.unread, [reply("r1_words", 4)], "the reply the owner had not read");
    }

    /// A writer spoken to in its own words, as cells were before a line took the owner's messages, whose words say how
    /// the engine writes its answers, and the merge; the card shows the text. The block `notes` is named like no cell's
    /// words and is none. It is a flow such works were on, which the page reads them by.
    fn asking() -> Compiled {
        asking_with(r#"card = ["text"]"#)
    }

    /// The flow [`asking`] with this line for its card.
    fn asking_with(card: &str) -> Compiled {
        asking_of(card, true)
    }

    /// The flow [`asking`] where the writer is not spoken to: no cell has words.
    fn asking_without_words() -> Compiled {
        asking_of(r#"card = ["text"]"#, false)
    }

    /// The flow [`asking`] with this line for its card; its writer is spoken to in `write_words` if `words`, and not if
    /// not.
    fn asking_of(card: &str, words: bool) -> Compiled {
        let text = format!(
            r#"
            name = "asking"
            order = ["write", "merge"]
            {card}
            [limits]
            runs = 3
            returns = 2
            calls = 3
            leaves = 3
        "#
        );
        let write = if words {
            r#"
            title = "Write"
            kind = "agent"
            line = "main"
            task = "Write."
            watches = ["request", "write_words"]
            outputs = ["text", "notes", "write_words"]
            [kinds]
            request = "last_and_latest"
            write_words = "all"
        "#
        } else {
            r#"
            title = "Write"
            kind = "agent"
            line = "main"
            task = "Write."
            watches = ["request"]
            outputs = ["text", "notes"]
            [kinds]
            request = "last_and_latest"
        "#
        };
        let merge = r#"
            title = "Merge"
            kind = "engine"
            act = "merge"
            watches = ["text", "main", "notes"]
            outputs = ["merged"]
        "#;
        let mut files = test_support::texts(&[
            (&flow::waits_file(), include_str!("../../../flow/agents/waits.toml")),
            (
                &flow::act_file("merge"),
                include_str!("../../../flow/agents/acts/merge.toml"),
            ),
            ("lines/main.toml", ""),
            ("blocks/request.toml", "from = \"owner\"\n"),
            ("blocks/main.toml", "from = \"main\"\n"),
            ("blocks/text.toml", ""),
            ("blocks/notes.toml", ""),
            ("blocks/merged.toml", "shown = true\n"),
        ]);
        if words {
            files.extend(test_support::texts(&[(
                "blocks/write_words.toml",
                "from = \"words\"\nrecords_entries = true\ninterrupts = true\n[writes]\n\
                     owner = \"The owner:\\n\\n{words}\"\nreply = \"An agent:\\n\\n{reply}\"\n",
            )]));
        }
        let source = Source {
            flow: text,
            cells: [("write", write), ("merge", merge)]
                .iter()
                .map(|(id, text)| (id.to_string(), text.to_string()))
                .collect(),
            files,
        };
        let has = Has {
            sources: ["answer", "main", "words"].iter().map(|s| s.to_string()).collect(),
            acts: ["merge".to_string()].into(),
            ..Has::default()
        };
        compile(&source, &has).expect("the definition compiles")
    }

    // The flow says which block is a cell's words and which blocks its card shows, and what is new follows it: a cell's
    // answer that says nothing is no reply, a block named like words that no cell declares has none, and what the owner
    // has cleared is not counted again.
    #[test]
    fn what_is_new_in_a_work_follows_what_its_flow_declares() {
        let flow = asking();
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "asking".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Write".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let on = crate::On::installed_flow(&flow);
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        person(&mut work, "request", 2, false);
        spoken(&mut work, "write_words", 3, false);
        // A run answers the owner and writes the text; a later run answers with nothing but the engine's own words; and
        // another writes a block that is no cell's words.
        run(&mut work, "text", 5, false);
        run(&mut work, "write_words", 5, false);
        run(&mut work, "write_words", 7, false);
        run(&mut work, "notes", 9, false);
        for (name, at, content) in [
            ("text", 5, "The text."),
            ("write_words", 5, "An agent:\n\nIt is done."),
            ("write_words", 7, "An agent:\n\n"),
            ("notes", 9, "Written."),
        ] {
            work.contents
                .insert((BlockId::from(name), Seq(at)), content.to_string().into());
        }
        let kept = |work: &Work| -> News {
            let kept = Kept {
                head: &head,
                item: &item,
                flow: &flow,
                on: &on,
                accounts: None,
                passed: &[],
                work,
            };
            assert_eq!(words_of(&kept), vec![block("write_words")]);
            assert_eq!(card_of(&kept), vec![datum("text")]);
            news_kept(&kept)
        };
        let news = kept(&work);
        assert_eq!(
            news.sections,
            [Section {
                block: block("text"),
                read: None
            }]
        );
        assert_eq!(news.unread, [reply("write_words", 5)]);
        clear(&mut work, 10, 5);
        let cleared = kept(&work);
        assert!(
            cleared.sections.is_empty(),
            "what stands at or before the clear is read"
        );
        assert_eq!(
            cleared.unread,
            [reply("write_words", 5)],
            "a clear of the sections reads no message"
        );
    }

    // What is new in a work follows the version of its flow it is on, not the flow installed (principle
    // the-past-as-it-ran): a work that ended on an earlier version has the card and the cells' words that version
    // declares, and one on no version kept, the card of the flow installed. Fails where the flow installed is read for a
    // work on an earlier version, so that the card shows another block, or where an earlier version's card is read for
    // one on none.
    #[test]
    fn what_is_new_in_a_work_follows_the_version_it_is_on_and_a_work_on_none_the_card_of_the_flow_installed() {
        let earlier = asking();
        let installed = asking_with(r#"card = ["notes"]"#);
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "asking".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Write".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        person(&mut work, "request", 2, false);
        spoken(&mut work, "write_words", 3, false);
        run(&mut work, "text", 5, false);
        run(&mut work, "write_words", 5, false);
        run(&mut work, "notes", 9, false);
        for (name, at, content) in [
            ("text", 5, "The text."),
            ("write_words", 5, "An agent:\n\nIt is done."),
            ("notes", 9, "Written."),
        ] {
            work.contents
                .insert((BlockId::from(name), Seq(at)), content.to_string().into());
        }
        let news_on = |on: &crate::On| -> News {
            let kept = Kept {
                head: &head,
                item: &item,
                flow: &installed,
                on,
                accounts: None,
                passed: &[],
                work: &work,
            };
            news_kept(&kept)
        };
        let on_earlier = crate::On::Earlier {
            version: "an earlier one".to_string(),
            outline: Arc::new(flow::Outline::of(&earlier)),
            end: decide::End::Merged,
            reading: decide::Reading::default(),
        };
        // On the earlier version: its card and its cells' words, whatever the flow installed says.
        let earlier_news = news_on(&on_earlier);
        assert_eq!(
            earlier_news.sections,
            [Section {
                block: block("text"),
                read: None
            }]
        );
        assert_eq!(earlier_news.unread, [reply("write_words", 5)]);
        // On none kept: the card of the flow installed, and no words of any version to read a reply by.
        let on_none = crate::On::NotKept {
            end: decide::End::Merged,
        };
        let none_news = news_on(&on_none);
        assert_eq!(
            none_news.sections,
            [Section {
                block: block("notes"),
                read: None
            }]
        );
        assert!(
            none_news.unread.is_empty(),
            "no words of any version to read a reply by"
        );
    }

    // What a work was told on a version it passed through is read by the words that version declared, though the version
    // it is on has none of them (principle the-past-as-it-ran): the cells' words and the answers' template are those of
    // every version the work was on, and a version that declares none makes no reply of what it holds. Fails where the
    // versions passed are left out of the words, so that the reply of the earlier cell is lost, or out of the template,
    // so that an answer that says nothing but the engine's own words is a reply.
    #[test]
    fn the_words_of_the_versions_a_work_passed_through_are_read_by_the_words_each_declared() {
        let before = asking();
        let now = asking_without_words();
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "asking".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Write".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let on = crate::On::installed_flow(&now);
        let mut work = Work::default();
        follow(&mut work, 1, true, FollowCause::Asked { why: None }, Some(1));
        person(&mut work, "request", 2, false);
        spoken(&mut work, "write_words", 3, false);
        // One run answers the owner; a later one answers with the engine's own words alone.
        run(&mut work, "write_words", 5, false);
        run(&mut work, "write_words", 7, false);
        for (at, content) in [(5, "An agent:\n\nIt is done."), (7, "An agent:\n\n")] {
            work.contents
                .insert((BlockId::from("write_words"), Seq(at)), content.to_string().into());
        }
        // The cell the words are said to began a run from them, on the version it was on then.
        began(&mut work, 4, "write", "write_words", Some(3));
        let passed = [Arc::new(flow::Outline::of(&before))];
        let with = Kept {
            head: &head,
            item: &item,
            flow: &now,
            on: &on,
            accounts: None,
            passed: &passed,
            work: &work,
        };
        assert_eq!(words_of(&with), vec![block("write_words")]);
        assert_eq!(replies_of(&with).expect("held"), vec![(block("write_words"), Seq(5))]);
        assert_eq!(taken_of(&with), vec![(block("write_words"), Seq(3))]);
        let without = Kept { passed: &[], ..with };
        assert_eq!(words_of(&without), Vec::<BlockId>::new());
        assert_eq!(replies_of(&without).expect("held"), Vec::<(BlockId, Seq)>::new());
        assert_eq!(taken_of(&without), Vec::<(BlockId, Seq)>::new());
    }

    /// A run of the cell began from this version of its words, or none.
    fn began(work: &mut Work, run: u64, cell: &str, block_name: &str, from: Option<u64>) {
        work.records.push_started(decide::Started {
            run: RunId(run),
            cell: cell.into(),
            at: Seq(run),
            because: Vec::new(),
            basis: BTreeMap::from([(block(block_name), from.map(Seq))]),
        });
    }

    /// A version of the block was put into the round of the run, at this place.
    fn put_in(work: &mut Work, run: u64, name: &str, version: u64, at: u64) {
        work.records.push_put_in(decide::PutIn {
            adopted_main: false,
            run: RunId(run),
            block: block(name),
            version: Seq(version),
            at: Seq(at),
        });
    }

    fn taken_in(work: &Work) -> Vec<u64> {
        let words = [("r1".into(), block("r1_words"))];
        taken(&work.records, &words).into_iter().map(|(_, at)| at.0).collect()
    }

    // Reference: decision words-are-put-into-a-round-under-way: words put into a round under way reach the cell, so the
    // cell was told them though the run began from an earlier version. Fails where only the version a run began from
    // counts as told: the second saying then reads as not taken, as the page drew it once in #468.
    #[test]
    fn what_was_put_into_a_round_under_way_is_taken_though_the_run_began_from_an_earlier_version() {
        let mut work = Work::default();
        spoken(&mut work, "r1_words", 2, false);
        began(&mut work, 3, "r1", "r1_words", Some(2));
        spoken(&mut work, "r1_words", 5, false);
        assert_eq!(taken_in(&work), [2], "the second saying was told to no run yet");
        put_in(&mut work, 3, "r1_words", 5, 6);
        assert_eq!(taken_in(&work), [2, 5], "put into the round, the second saying is told");
    }

    // Reference: the same rule as the walk's: a run that ended or was abandoned after the put-in was still told. Fails
    // where a run no longer open stops counting what it was told.
    #[test]
    fn what_a_run_was_told_stays_taken_after_the_run_is_abandoned() {
        let mut work = Work::default();
        spoken(&mut work, "r1_words", 2, false);
        began(&mut work, 3, "r1", "r1_words", Some(2));
        spoken(&mut work, "r1_words", 5, false);
        put_in(&mut work, 3, "r1_words", 5, 6);
        work.records.push_abandoned(decide::Abandoned {
            run: RunId(3),
            at: Seq(7),
            guarded: false,
            why: None,
        });
        assert_eq!(taken_in(&work), [2, 5]);
    }

    // Reference: a version is taken by a run of the cell whose words it is and by none other. Fails where a put-in of
    // another cell's run, or of another block, or a run that began before the words, counts for the cell.
    #[test]
    fn a_version_is_taken_only_by_a_run_of_its_cell_told_of_that_block() {
        let mut work = Work::default();
        spoken(&mut work, "r1_words", 2, false);
        spoken(&mut work, "r1_words", 5, false);
        began(&mut work, 3, "other", "r1_words", Some(2));
        put_in(&mut work, 3, "r1_words", 5, 6);
        began(&mut work, 4, "r1", "r1_words", None);
        put_in(&mut work, 4, "r1_card", 5, 7);
        assert_eq!(
            taken_in(&work),
            Vec::<u64>::new(),
            "no run of the cell was told of its words"
        );
        began(&mut work, 8, "r1", "r1_words", Some(2));
        assert_eq!(
            taken_in(&work),
            [2],
            "a run of the cell began from the first, and told of no later one"
        );
    }

    // Reference: the module's own rule that a cell's own words are no owner's words to take: a version a run wrote is the
    // cell's reply, which no run is told as words to it. Fails where a reply of the cell, standing at or before the version a run was told, is listed as taken.
    #[test]
    fn a_reply_of_the_cell_is_no_version_that_is_taken() {
        let mut work = Work::default();
        spoken(&mut work, "r1_words", 2, false);
        began(&mut work, 3, "r1", "r1_words", Some(2));
        // The cell answers, the owner speaks again, and a later run begins from the second saying: the reply stands
        // between the two sayings, at or before what the run was told.
        run(&mut work, "r1_words", 4, false);
        spoken(&mut work, "r1_words", 5, false);
        began(&mut work, 7, "r1", "r1_words", Some(5));
        assert_eq!(taken_in(&work), [2, 5]);
    }

    /// What the whole reading of the work gives of each words block, by the block: its replies ([`replies_of`]), its
    /// messages (its replies, and each version a person or, as the owner's words, the outside wrote with something in
    /// it), and the versions its cell was told ([`taken_of`]).
    #[allow(clippy::type_complexity)]
    fn said_whole(kept: &Kept<'_>) -> BTreeMap<BlockId, (Vec<Seq>, Vec<Seq>, Vec<Seq>)> {
        let records = &kept.work.records;
        let replies = replies_of(kept).expect("held");
        let taken = taken_of(kept);
        let mut blocks = words_of(kept);
        blocks.sort();
        blocks.dedup();
        (blocks.into_iter())
            .map(|block| {
                let of = |list: &[(BlockId, Seq)]| -> Vec<Seq> {
                    let mut out: Vec<Seq> = list.iter().filter(|(b, _)| *b == block).map(|(_, at)| *at).collect();
                    out.sort();
                    out
                };
                // The owner's words are what the outside wrote of a block that the version the work is on, or one it
                // was on before, writes from the owner's words.
                let owners = (kept.on.outline().into_iter().chain(kept.passed.iter().map(|o| &**o)))
                    .any(|outline| outline.from.get(&block).is_some_and(|from| from == flow::WORDS));
                let replied = of(&replies);
                let mut messages: Vec<Seq> = (records.written.iter())
                    .filter(|w| w.block == block && !w.empty && (w.by == Outsider::Person || owners))
                    .map(|w| w.at)
                    .chain(replied.iter().copied())
                    .collect();
                messages.sort();
                (block.clone(), (replied, messages, of(&taken)))
            })
            .collect()
    }

    /// What kept words give of each words block, as [`said_whole`] gives it of the whole reading.
    #[allow(clippy::type_complexity)]
    fn said_kept(kept: &Kept<'_>, words: &Words) -> BTreeMap<BlockId, (Vec<Seq>, Vec<Seq>, Vec<Seq>)> {
        let records = &kept.work.records;
        (words.blocks.iter())
            .map(|(block, said)| {
                let taken: Vec<Seq> = (records.written.iter())
                    .filter(|w| w.block == *block && said.takes(w.at))
                    .map(|w| w.at)
                    .collect();
                (block.clone(), (said.replies.clone(), said.messages.clone(), taken))
            })
            .collect()
    }

    // The words kept of a work as its records grow, caught up after each entry, are what the whole reading of the work
    // gives after it, of a work on the flow installed and of one whose cell with words was taken out by the version it
    // is on now: replies, one before the owner spoke and one whose answer says nothing among the versions that are none;
    // the owner's words, one that holds nothing; a person's words; the starts of the cell's runs, a version put into a
    // round, and one put in to a run before it started. Words kept are read again where the version the work is on
    // changes, and where only the outlines it was on before do. Fails where a reply, a message or what a cell was told
    // is kept otherwise than the whole reading gives it, or a catch-up loses what it read before.
    #[test]
    fn the_words_kept_as_the_work_grows_are_what_the_whole_reading_gives_after_each_entry() {
        let with_words = asking();
        let without = asking_without_words();
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "asking".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Write".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        let item = Item::new(ItemNumber(1), Time(0), first, Vec::new());
        let passed = [Arc::new(flow::Outline::of(&with_words))];
        let says = |text: &str| format!("An agent:\n\n{text}");
        type Step = Box<dyn Fn(&mut Work)>;
        let reply = |at: u64, content: String| -> Step {
            Box::new(move |work: &mut Work| {
                run(work, "write_words", at, false);
                work.contents
                    .insert((block("write_words"), Seq(at)), content.clone().into());
            })
        };
        let steps: Vec<Step> = vec![
            Box::new(|work: &mut Work| person(work, "request", 1, false)),
            reply(2, says("Early.")),
            Box::new(|work: &mut Work| spoken(work, "write_words", 3, false)),
            Box::new(|work: &mut Work| began(work, 4, "write", "write_words", Some(3))),
            reply(5, says("Done.")),
            Box::new(|work: &mut Work| spoken(work, "write_words", 6, true)),
            Box::new(|work: &mut Work| spoken(work, "write_words", 7, false)),
            reply(8, says("")),
            Box::new(|work: &mut Work| put_in(work, 4, "write_words", 7, 9)),
            Box::new(|work: &mut Work| person(work, "write_words", 10, false)),
            Box::new(|work: &mut Work| began(work, 11, "write", "write_words", Some(10))),
            Box::new(|work: &mut Work| run(work, "write_words", 12, true)),
            reply(13, says("Again.")),
            // The owner's words put in to a run before it started, as records at fault may hold, and its start from
            // earlier words: the run was told the words put in.
            Box::new(|work: &mut Work| spoken(work, "write_words", 14, false)),
            Box::new(|work: &mut Work| put_in(work, 16, "write_words", 14, 15)),
            Box::new(|work: &mut Work| began(work, 16, "write", "write_words", Some(10))),
        ];
        // The work on the flow installed, and on one whose cell with words was taken out, the earlier version passed.
        let cases = [
            (crate::On::installed_flow(&with_words), &with_words, &[][..]),
            (crate::On::installed_flow(&without), &without, &passed[..]),
        ];
        for (on, flow, passed) in &cases {
            let mut work = Work::default();
            let mut words = Words::default();
            for (n, step) in steps.iter().enumerate() {
                step(&mut work);
                let kept = Kept {
                    head: &head,
                    item: &item,
                    flow,
                    on,
                    accounts: None,
                    passed,
                    work: &work,
                };
                let by = (on.version(), work.readings.len());
                words.catch_up(&kept, by).expect("held");
                assert_eq!(
                    said_kept(&kept, &words),
                    said_whole(&kept),
                    "after step {n}, passed: {}",
                    passed.len()
                );
                assert_eq!(
                    said_kept(&kept, &Words::whole(&kept, by).expect("held")),
                    said_whole(&kept),
                    "whole after step {n}"
                );
            }
            let kept = Kept {
                head: &head,
                item: &item,
                flow,
                on,
                accounts: None,
                passed,
                work: &work,
            };
            let said = &said_whole(&kept)[&block("write_words")];
            assert_eq!(said.0, [Seq(5), Seq(13)], "the replies, passed: {}", passed.len());
        }
        // The words kept of the work on the first version, caught up once the work is on the second with no version
        // before it kept, are read again: no version it is on or was on declares the cell's words any more.
        let mut work = Work::default();
        for step in &steps {
            step(&mut work);
        }
        let first = Kept {
            head: &head,
            item: &item,
            flow: cases[0].1,
            on: &cases[0].0,
            accounts: None,
            passed: cases[0].2,
            work: &work,
        };
        let second = Kept {
            flow: cases[1].1,
            on: &cases[1].0,
            passed: &[],
            ..first
        };
        let mut words = Words::whole(&first, (cases[0].0.version(), 0)).expect("held");
        words.catch_up(&second, (cases[1].0.version(), 0)).expect("held");
        assert_ne!(
            said_whole(&first),
            said_whole(&second),
            "the versions differ in the words"
        );
        assert_eq!(said_kept(&second, &words), said_whole(&second));
        // The words kept of the work, caught up once an outline it was on before names another words block while the
        // version it is on stays, are read again: the key's outlines changed, not its version.
        let mut renamed = flow::Outline::of(&with_words);
        for words in renamed.cells.iter_mut().filter_map(|cell| cell.words.as_mut()) {
            words.block = block("later_words");
        }
        let renamed = [Arc::new(renamed)];
        let third = Kept {
            passed: &renamed,
            ..first
        };
        let by = (cases[0].0.version(), 0);
        let mut words = Words::whole(&first, by).expect("held");
        words.catch_up(&third, by).expect("held");
        assert!(
            words.of(&block("later_words")).is_some(),
            "the outlines' words are read again"
        );
        assert_eq!(said_kept(&third, &words), said_whole(&third));
    }

    /// The work kept, of this flow on the version installed, its head and item made up.
    fn kept_of<'k>(
        flow: &'k Compiled,
        on: &'k crate::On,
        work: &'k Work,
        item: &'k Item,
        head: &'k WorkHead,
    ) -> Kept<'k> {
        Kept {
            head,
            item,
            flow,
            on,
            accounts: None,
            passed: &[],
            work,
        }
    }

    /// The head and item of a work of the flow [`asking`].
    fn asking_head() -> (WorkHead, Item) {
        let head = WorkHead {
            number: WorkNumber(1),
            item: ItemNumber(1),
            flow: "asking".to_string(),
            added: Time(0),
        };
        let first = First {
            title: "Write".to_string(),
            level: None,
            project: None,
            depends_on: Vec::new(),
            tags: Vec::new(),
            continues: None,
        };
        (head, Item::new(ItemNumber(1), Time(0), first, Vec::new()))
    }

    /// The owner's words to the writer, the `n`th, and a run of the writer begun from them, in the first two of five
    /// places; then, if `answered`, the run's finish with its answer, in the fifth.
    fn said_once_more(work: &mut Work, n: u64, answered: bool) {
        let place = 5 * n;
        spoken(work, "write_words", place + 1, false);
        began(work, place + 2, "write", "write_words", Some(place + 1));
        if answered {
            work.records.push_finished(Finished {
                run: RunId(place + 2),
                at: Seq(place + 5),
                writes: vec![Write {
                    block: block("write_words"),
                    meaning_unchanged: false,
                    value: None,
                    empty: false,
                }],
                dealt_with: None,
                waits_for: None,
                waits_for_questions: None,
            });
            work.contents
                .insert((block("write_words"), Seq(place + 5)), "An agent:\n\nDone.".into());
        }
    }

    /// How many entries of the work, its records and their index catching its words up reads, once one more of the
    /// owner's words, a run begun from them, its round and the words put into it come after this many words, each
    /// answered, were read. The records hold no fault, so that the run a version was put in to is found through their
    /// index, which is built before.
    fn read_for_one_more_message(messages: u64) -> u64 {
        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        let mut work = Work::default();
        for n in 0..messages {
            said_once_more(&mut work, n, true);
        }
        let by = (on.version(), 0);
        let mut words = Words::whole(&kept_of(&flow, &on, &work, &item, &head), by).expect("held");
        assert!(work.records.orderly(), "the records' index is built");
        said_once_more(&mut work, messages, false);
        let (run, place) = (RunId(5 * messages + 2), 5 * messages);
        work.records.push_rounds(decide::Round {
            run,
            at: Seq(place + 3),
        });
        put_in(&mut work, run.0, "write_words", place + 1, place + 4);
        let kept = kept_of(&flow, &on, &work, &item, &head);
        let before = decide::entries_read();
        words.catch_up(&kept, by).expect("held");
        let read = decide::entries_read() - before;
        let said = words.of(&block("write_words")).expect("the words are kept");
        assert_eq!(said.messages.len() as u64, 2 * messages + 1);
        assert_eq!(said.told, Some(Seq(place + 1)), "the words put in are told");
        read
    }

    // One more of the owner's words, a run begun from them, its round and the words put into it are caught up reading as
    // many entries of the work, its records and their index after 2,000 messages as after 20: the entries added alone.
    // Fails where the words are read again from the first, or what a run was told is read of every run or every version
    // put in.
    #[test]
    fn one_more_message_reads_as_many_entries_after_many_messages_as_after_few() {
        assert_eq!(read_for_one_more_message(1_000), read_for_one_more_message(10));
    }

    // Words caught up, then given an entry at a place before one read, are read again from the first and are what the
    // whole reading gives: the owner's words written before an answer read already make that answer a reply. Fails where
    // a catch-up reads such an entry as if it came last, so that the reply is lost.
    #[test]
    fn words_given_an_entry_before_one_read_are_read_again_from_the_first() {
        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        let mut work = Work::default();
        run(&mut work, "write_words", 5, false);
        work.contents
            .insert((block("write_words"), Seq(5)), "An agent:\n\nDone.".into());
        let by = (on.version(), 0);
        let mut words = Words::whole(&kept_of(&flow, &on, &work, &item, &head), by).expect("held");
        let said = words.of(&block("write_words")).expect("the words are kept");
        assert_eq!(
            said.replies,
            Vec::<Seq>::new(),
            "no words of the owner's came before the answer"
        );
        spoken(&mut work, "write_words", 3, false);
        let kept = kept_of(&flow, &on, &work, &item, &head);
        words.catch_up(&kept, by).expect("held");
        assert_eq!(said_kept(&kept, &words), said_whole(&kept));
        let said = words.of(&block("write_words")).expect("the words are kept");
        assert_eq!(said.replies, [Seq(5)]);
    }

    /// A run of the writer finished with this answer, written at this place.
    fn answered(work: &mut Work, run: u64, at: u64) {
        work.records.push_finished(Finished {
            run: RunId(run),
            at: Seq(at),
            writes: vec![Write {
                block: block("write_words"),
                meaning_unchanged: false,
                value: None,
                empty: false,
            }],
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        work.contents
            .insert((block("write_words"), Seq(at)), "An agent:\n\nDone.".into());
    }

    // Reference: decision the-owner-speaks-to-a-line: a cell is given the owner's words whole, so a
    // reply answers the latest words its run was told of, and words said while the round ran and not put into it wait for
    // the next run. Fails where a reply is tied to the latest words said before it (the second saying, which its run
    // never saw, would then be the one it answers), where words a run was told are answered twice, where a run told of
    // nothing new answers some words, or where catching up differs from reading the work whole.
    #[test]
    fn a_reply_answers_the_latest_of_the_owners_words_its_run_was_told_that_no_reply_before_it_answered() {
        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        let by = (on.version(), 0);
        let mut work = Work::default();
        let mut words = Words::default();
        type Step = Box<dyn Fn(&mut Work)>;
        let steps: Vec<Step> = vec![
            // The first saying, a run begun from it, and a second saying while its round runs, put into no round.
            Box::new(|work| spoken(work, "write_words", 1, false)),
            Box::new(|work| began(work, 2, "write", "write_words", Some(1))),
            Box::new(|work| spoken(work, "write_words", 3, false)),
            // The run answers: its reply answers the first saying only.
            Box::new(|work| answered(work, 2, 5)),
            // A later run begun from the second saying answers that.
            Box::new(|work| began(work, 6, "write", "write_words", Some(3))),
            Box::new(|work| answered(work, 6, 8)),
            // A run begun from the cell's own reply, told of no words not answered yet: it answers none.
            Box::new(|work| began(work, 9, "write", "write_words", Some(8))),
            Box::new(|work| answered(work, 9, 11)),
            // A third saying put into the round of a run begun from the first: the run was told of it.
            Box::new(|work| spoken(work, "write_words", 12, false)),
            Box::new(|work| began(work, 13, "write", "write_words", Some(8))),
            Box::new(|work| put_in(work, 13, "write_words", 12, 14)),
            Box::new(|work| answered(work, 13, 15)),
        ];
        for (n, step) in steps.iter().enumerate() {
            step(&mut work);
            let kept = kept_of(&flow, &on, &work, &item, &head);
            words.catch_up(&kept, by).expect("held");
            assert_eq!(
                words.of(&block("write_words")),
                Words::whole(&kept, by).expect("held").of(&block("write_words")),
                "after step {n}"
            );
        }
        let said = words.of(&block("write_words")).expect("the words are kept");
        let replies_to = |reply: u64| said.replies_to(Seq(reply)).map(|at| at.0);
        assert_eq!(replies_to(5), Some(1), "the run was told of the first saying alone");
        assert_eq!(replies_to(8), Some(3), "the run began from the second saying");
        assert_eq!(replies_to(11), None, "the run was told of no words not answered yet");
        assert_eq!(replies_to(15), Some(12), "the third saying was put into the round");
        assert_eq!(replies_to(3), None, "the owner's words answer none");
    }

    /// Whether the owner has read the message, read from every entry of the work as the conversation was read before the
    /// records' index kept what bears on a message: what the reading through the index is held to.
    fn is_read_whole(work: &Work, of: &Heard) -> bool {
        let at = match of {
            Heard::Reply { at, .. } => *at,
            Heard::Talk { n } => match work.talked.iter().find(|message| message.n == *n) {
                Some(message) => message.at,
                None => return false,
            },
        };
        let records = &work.records;
        let mut latest: Option<(Seq, bool)> = None;
        let mut says = |place: Seq, read: bool| {
            if latest.is_none_or(|(was, _)| place > was) {
                latest = Some((place, read));
            }
        };
        if let Some(follow) = (records.follow()).filter(|follow| follow.baseline.is_some_and(|b| at <= b)) {
            says(follow.at, true);
        }
        for clear in (records.clears.iter()).filter(|c| c.reach == Reach::Everything && at <= c.upto) {
            says(clear.at, true);
        }
        match of {
            Heard::Talk { .. } => {
                for message in (work.talked.iter()).filter(|m| m.who == work::talk::Who::Owner && m.at > at) {
                    says(message.at, true);
                }
            }
            Heard::Reply { block, .. } => {
                for written in (records.written.iter()).filter(|w| &w.block == block && !w.empty && w.at > at) {
                    says(written.at, true);
                }
            }
        }
        for mark in records.read_marks.iter().filter(|mark| &mark.of == of) {
            says(mark.at, mark.read);
        }
        latest.is_some_and(|(_, read)| read)
    }

    // What is new in a work, read from the words and the card the driver keeps as the records grow and from the
    // records' index, is what the whole reading gives after every entry, and whether each message is read is what
    // reading every entry gives: of a card whose block a run, the owner on the page and another person write, one
    // version holding nothing; replies, the owner's words to the cell and messages of the talk on both sides; marks of
    // read and unread on replies and on messages of the talk; a clear of the sections and one of everything; and a
    // follow with a baseline, then another. Fails where a section, its version read, a message unread or a message's
    // being read is told otherwise than reading every entry tells it.
    #[test]
    fn what_is_new_read_from_what_is_kept_is_what_reading_every_entry_gives_after_each_entry() {
        use work::talk::Who;

        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        type Step = Box<dyn Fn(&mut Work)>;
        let reply_at = |at: u64, text: &'static str| -> Step {
            Box::new(move |work: &mut Work| {
                run(work, "write_words", at, false);
                work.contents
                    .insert((block("write_words"), Seq(at)), format!("An agent:\n\n{text}").into());
            })
        };
        let steps: Vec<Step> = vec![
            Box::new(|work: &mut Work| person(work, "request", 1, false)),
            Box::new(|work: &mut Work| run(work, "text", 2, false)),
            Box::new(|work: &mut Work| follow(work, 3, true, FollowCause::Asked { why: None }, Some(2))),
            Box::new(|work: &mut Work| spoken(work, "write_words", 4, false)),
            reply_at(5, "Done."),
            Box::new(|work: &mut Work| run(work, "text", 6, false)),
            // The owner writes the card's block on the page; what follows is no longer the owner's act.
            Box::new(|work: &mut Work| {
                owner_wrote(work, "text", 7);
                work.moments.push(work::Moment {
                    from: Seq(8),
                    at: work::Time(0),
                    launch: None,
                    applied: None,
                });
            }),
            Box::new(|work: &mut Work| talked(work, 8, Who::Architect)),
            Box::new(|work: &mut Work| talked(work, 9, Who::Owner)),
            Box::new(|work: &mut Work| talked(work, 10, Who::Architect)),
            reply_at(11, "Again."),
            Box::new(|work: &mut Work| mark(work, 12, reply("write_words", 5), true)),
            Box::new(|work: &mut Work| mark(work, 13, Heard::Talk { n: 3 }, true)),
            Box::new(|work: &mut Work| mark(work, 14, reply("write_words", 5), false)),
            Box::new(|work: &mut Work| clear(work, 15, 14)),
            Box::new(|work: &mut Work| run(work, "text", 16, true)),
            Box::new(|work: &mut Work| clear_everything(work, 17, 11)),
            reply_at(18, "Later."),
            Box::new(|work: &mut Work| spoken(work, "write_words", 19, false)),
            Box::new(|work: &mut Work| mark(work, 20, reply("write_words", 18), false)),
            Box::new(|work: &mut Work| talked(work, 21, Who::Architect)),
            Box::new(|work: &mut Work| mark(work, 22, Heard::Talk { n: 1 }, false)),
            Box::new(|work: &mut Work| follow(work, 23, true, FollowCause::Asked { why: None }, Some(21))),
            reply_at(24, "Last."),
            Box::new(|work: &mut Work| person(work, "text", 25, false)),
        ];
        let messages: Vec<Heard> = [5, 11, 18, 24, 6]
            .into_iter()
            .map(|at| reply("write_words", at))
            .chain((1..=5).map(|n| Heard::Talk { n }))
            .collect();
        let mut work = Work::default();
        let (mut words, mut card) = (Words::default(), Card::default());
        let mut reads = BTreeSet::new();
        for (n, step) in steps.iter().enumerate() {
            step(&mut work);
            let kept = kept_of(&flow, &on, &work, &item, &head);
            let by = (on.version(), work.readings.len());
            words.catch_up(&kept, by).expect("held");
            card.catch_up(&kept, by);
            let news = of_work(&kept, &words, &card);
            assert_eq!(news, of_work_whole(&kept).expect("held"), "after step {n}");
            reads.extend(news.sections.iter().map(|section| section.read));
            for heard in &messages {
                let read = work::conversation::is_read(&work, heard);
                assert_eq!(read, is_read_whole(&work, heard), "{heard:?} after step {n}");
            }
        }
        // The history reaches what it is meant to: a section whose version read is the one before the baseline, and
        // messages unread at the end.
        assert!(reads.contains(&Some(Seq(2))), "{reads:?}");
        let kept = kept_of(&flow, &on, &work, &item, &head);
        assert_eq!(
            of_work(&kept, &words, &card).unread,
            [reply("write_words", 24)],
            "the last reply alone is unread after the second follow"
        );
    }

    /// One more message of the owner's words, the run of the writer begun from them, and its reply writing the card's
    /// block, the `n`th, in four places, as the engine writes them: the records hold no fault, so that what is read of
    /// a run is read through their index.
    fn round_said(work: &mut Work, n: u64) {
        let place = 4 * n;
        spoken(work, "write_words", place + 1, false);
        began(work, place + 2, "write", "write_words", Some(place + 1));
        work.records.push_finished(Finished {
            run: RunId(place + 2),
            at: Seq(place + 3),
            writes: ["write_words", "text"]
                .into_iter()
                .map(|name| Write {
                    block: block(name),
                    meaning_unchanged: false,
                    value: None,
                    empty: false,
                })
                .collect(),
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        work.contents
            .insert((block("write_words"), Seq(place + 3)), "An agent:\n\nDone.".into());
    }

    /// How many entries of the records, their index and the work reading whether the owner has read the latest reply
    /// reads, once the owner marks it after this many rounds of words and replies, each reply marked read.
    fn read_for_one_more_mark(rounds: u64) -> u64 {
        let mut work = Work::default();
        follow(&mut work, 0, true, FollowCause::Asked { why: None }, None);
        for n in 0..rounds {
            round_said(&mut work, n);
            mark(&mut work, 4 * n + 4, reply("write_words", 4 * n + 3), true);
        }
        let latest = reply("write_words", 4 * rounds - 1);
        assert!(
            work::conversation::is_read(&work, &latest),
            "the records' index is built"
        );
        mark(&mut work, 4 * rounds + 1, latest.clone(), false);
        let before = decide::entries_read();
        let read = work::conversation::is_read(&work, &latest);
        let counted = decide::entries_read() - before;
        assert!(!read, "the latest mark says the reply is unread");
        assert_eq!(read, is_read_whole(&work, &latest));
        counted
    }

    // One more mark of the owner on a reply is read, with whether the reply is read, reading as many entries after 2,000
    // messages each marked as after 20: the mark added and the reply's own entries. Fails where a reply's marks are
    // found among every mark, or the owner's words after it among every write of its block.
    #[test]
    fn one_more_mark_reads_as_many_entries_after_many_messages_as_after_few() {
        assert_eq!(read_for_one_more_mark(1_000), read_for_one_more_mark(10));
    }

    /// How many entries of the records, their index and the work reading what is new in a work reads, from the words
    /// and card kept, after this many rounds of the owner's words, the writer's reply writing the card's block, and a
    /// message of the architect answered by the owner; the last round's reply and message unread, and the first reply
    /// marked unread.
    fn read_for_the_news(rounds: u64) -> (u64, News) {
        use work::talk::Who;

        let flow = asking();
        let (head, item) = asking_head();
        let on = crate::On::installed_flow(&flow);
        let mut work = Work::default();
        follow(&mut work, 0, true, FollowCause::Asked { why: None }, None);
        // Each round in eight places: four of the round, two of the talk, and two left free.
        for n in 0..rounds {
            round_said(&mut work, 2 * n);
            talked(&mut work, 8 * n + 5, Who::Architect);
            if n + 1 < rounds {
                talked(&mut work, 8 * n + 6, Who::Owner);
            }
        }
        mark(&mut work, 8 * rounds + 1, reply("write_words", 3), false);
        let by = (on.version(), work.readings.len());
        let kept = kept_of(&flow, &on, &work, &item, &head);
        let (words, card) = (Words::whole(&kept, by).expect("held"), Card::whole(&kept, by));
        assert!(work.records.orderly(), "the records' index is built");
        let before = decide::entries_read();
        let news = of_work(&kept, &words, &card);
        let read = decide::entries_read() - before;
        (read, news)
    }

    // What is new in a work is read, from the words and the card the driver keeps, reading as many entries of a work of
    // 2,000 messages as of one of 20: the card's block new, the last reply and the last message of the talk unread, and
    // the first reply marked unread. Fails where what is new reads every version of the card's block, every reply,
    // every message of the talk or every mark.
    #[test]
    fn what_is_new_reads_as_many_entries_of_a_long_work_as_of_a_short_one() {
        let (long, many) = read_for_the_news(1_000);
        let (short, few) = read_for_the_news(10);
        assert_eq!(many.sections.len(), 1);
        assert_eq!(many.unread.len(), 3, "{:?}", many.unread);
        assert_eq!(
            (many.sections.len(), many.unread.len()),
            (few.sections.len(), few.unread.len())
        );
        assert_eq!(long, short);
    }

    // The card kept is read again from the first where the card the work's version shows names other blocks, its
    // tally's key the same, and is what a card read whole gives where an entry comes at or before the latest one read.
    // Fails where a catch-up keeps the blocks of a card shown before.
    #[test]
    fn the_card_kept_is_read_again_where_an_entry_comes_before_one_read_or_the_card_shows_other_blocks() {
        let shown = asking();
        let other = asking_with(r#"card = ["notes"]"#);
        let (head, item) = asking_head();
        let (on, on_other) = (crate::On::installed_flow(&shown), crate::On::installed_flow(&other));
        let mut work = Work::default();
        run(&mut work, "text", 3, false);
        run(&mut work, "notes", 4, false);
        let by = (on.version(), 0);
        let mut card = Card::whole(&kept_of(&shown, &on, &work, &item, &head), by);
        assert_eq!(card.changed(&block("text")), Some(Seq(3)));
        // A person's version of the card's block at a place before the latest read.
        person(&mut work, "text", 2, false);
        let kept = kept_of(&shown, &on, &work, &item, &head);
        card.catch_up(&kept, by);
        let whole = Card::whole(&kept, by);
        assert_eq!(card.changed(&block("text")), whole.changed(&block("text")));
        // The card shows another block, the key the tally was read by staying.
        let kept = kept_of(&other, &on_other, &work, &item, &head);
        card.catch_up(&kept, by);
        assert_eq!(card.changed(&block("notes")), Some(Seq(4)));
        assert_eq!(card.changed(&block("text")), None, "a block the card no longer shows");
    }
}
