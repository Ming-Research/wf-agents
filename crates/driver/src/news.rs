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
//!   `conversation`): each new reply of a cell, and each message of the architect in the item's talk, an answer or a
//!   question alike. What the owner said in the talk, and the owner's words to a cell, are no messages to read: they
//!   are the owner's own. Nor is the architect's remark on a question, which the owner reads with the question. A
//!   message of the talk stands at a place in the order of what happened to the work as every other entry does (crate
//!   `work`, module `talk`).

use decide::{BlockId, CellId, Heard, Records, Seq};
use flow::CardEntry;
use work::Work;

use crate::Kept;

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
    /// Each message of the conversation the owner has not read, the replies in order, then the architect's messages in
    /// the order they were said.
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
        .filter(|message| message.who == work::talk::Who::Architect)
        .map(|message| Heard::Talk { n: message.n });
    News {
        followed: true,
        sections,
        unread: replies
            .chain(talk)
            .filter(|heard| !work::conversation::is_read(work, heard))
            .collect(),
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
pub fn replies_of(kept: &Kept<'_>) -> Vec<(BlockId, Seq)> {
    let outlines: Vec<&flow::Outline> = (kept.on.outline().into_iter())
        .chain(kept.passed.iter().map(|outline| &**outline))
        .collect();
    let template = |block: &BlockId| {
        (outlines.iter().flat_map(|outline| outline.cells.iter()))
            .filter_map(|cell| cell.words.as_ref().filter(|words| &words.block == block))
            .find_map(|words| words.writes.iter().find(|(name, _)| name == "reply"))
            .map(|(_, text)| text.as_str())
    };
    (replies(&kept.work.records, &words_of(kept)).into_iter())
        .filter(|(block, at)| {
            let content = kept.work.contents.get(&(block.clone(), *at));
            content.is_some_and(|content| !answer(template(block), content).trim().is_empty())
        })
        .collect()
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

/// What is new to the owner in the work's item.
pub fn of_work(kept: &Kept<'_>) -> News {
    news(kept.work, &card_of(kept), &replies_of(kept))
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
            who,
            after: 0,
            text: format!("message {n}"),
        });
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
        // Beside a reply, the talk's messages come last, and a section is no message.
        spoken(&mut work, "r1_words", 8, false);
        run(&mut work, "r1_words", 9, false);
        run(&mut work, "plan_owner", 10, false);
        let news = news_of(&work);
        assert_eq!(
            news.unread,
            [reply("r1_words", 9), Heard::Talk { n: 3 }, Heard::Talk { n: 4 }]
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
        assert_eq!(news_of(&work).unread, [reply("r1_words", 10), Heard::Talk { n: 4 }]);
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

    /// A writer that may be spoken to, whose words say how the engine writes its answers, and the merge; the card shows
    /// the text. The block `notes` is named like no cell's words and is none.
    fn asking() -> Compiled {
        asking_with(r#"card = ["text"]"#)
    }

    /// The flow [`asking`] with this line for its card.
    fn asking_with(card: &str) -> Compiled {
        asking_of(card, true)
    }

    /// The flow [`asking`] where the writer asks nothing and is not spoken to: no cell has words.
    fn asking_without_words() -> Compiled {
        asking_of(r#"card = ["text"]"#, false)
    }

    /// The flow [`asking`] with this line for its card; its writer asks the owner and is spoken to in `write_words` if
    /// `words`, and asks nothing if not.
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
        "#
        );
        let write = if words {
            r#"
            title = "Write"
            kind = "agent"
            effort = "high"
            line = "main"
            task = "Write."
            watches = ["request", "write_questions", "write_words"]
            outputs = ["text", "notes", "write_questions", "write_words"]
            [kinds]
            request = "last_and_latest"
            write_questions = "all"
            write_words = "all"
        "#
        } else {
            r#"
            title = "Write"
            kind = "agent"
            effort = "high"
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
            files.extend(test_support::texts(&[
                (
                    "blocks/write_questions.toml",
                    "from = \"answer\"\nrecords_entries = true\ninterrupts = true\n",
                ),
                (
                    "blocks/write_words.toml",
                    "from = \"words\"\nrecords_entries = true\ninterrupts = true\n[writes]\n\
                     owner = \"The owner:\\n\\n{words}\"\nreply = \"An agent:\\n\\n{reply}\"\n",
                ),
            ]));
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
                passed: &[],
                work,
            };
            assert_eq!(words_of(&kept), vec![block("write_words")]);
            assert_eq!(card_of(&kept), vec![datum("text")]);
            of_work(&kept)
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
                passed: &[],
                work: &work,
            };
            of_work(&kept)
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
            passed: &passed,
            work: &work,
        };
        assert_eq!(words_of(&with), vec![block("write_words")]);
        assert_eq!(replies_of(&with), vec![(block("write_words"), Seq(5))]);
        assert_eq!(taken_of(&with), vec![(block("write_words"), Seq(3))]);
        let without = Kept { passed: &[], ..with };
        assert_eq!(words_of(&without), Vec::<BlockId>::new());
        assert_eq!(replies_of(&without), Vec::<(BlockId, Seq)>::new());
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
}
