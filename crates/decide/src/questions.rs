//! The questions put to the owner and the owner's answers, as they stand (design document `data-and-context`, 32 to
//! 36): what the walk holds a work at a cell for, what the engine says the merge waits for, what a test of an answer
//! reads, and what the pages show.
//!
//! A question's versions are the entries written under its name, the latest being what it is now. Its answer is the
//! last answer given to that latest version: one given to an earlier version answers it no more. A question stands
//! until a version withdraws it, and holds its cell while it stands, its cell waits for it, and it has no answer.
//!
//! This module is the one place that rule is written: the walk reads it through its index, which takes each question's
//! entries from `entries` and asks [`Standing`] whether the question holds its cell, and whether it is the one a test of
//! an answer looks for.

use std::collections::BTreeMap;

use crate::flow::Answer;
use crate::records::{Answered, Questioned, Records, Seq};
use crate::shared::SharedVec;

/// A question as it stands now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Standing<'a> {
    /// Its latest version.
    pub latest: &'a Questioned,
    /// The last answer to its latest version, where it has one.
    pub answer: Option<&'a Answered>,
}

impl Standing<'_> {
    /// Whether it stands: no version withdrew it since it was last asked.
    pub fn stands(&self) -> bool {
        !self.latest.withdrawn
    }

    /// Whether it stands with no answer to its latest version.
    pub fn unanswered(&self) -> bool {
        self.stands() && self.answer.is_none()
    }

    /// Whether it holds the work at its cell: it stands unanswered, and its cell waits for the answer.
    pub fn holds(&self) -> bool {
        self.unanswered() && self.latest.waits
    }

    /// Whether it is the question the test of an answer `answer` looks for an answer to, asked about what the test
    /// reads: it stands, its latest version belongs to the cell the test names, and that version came after each of
    /// `about`, the latest version of each block the test reads. False where a block it reads has no version.
    pub fn asks_about(&self, answer: &Answer, about: &[Option<Seq>]) -> bool {
        let mut after: Option<Seq> = None;
        for version in about {
            let Some(version) = version else {
                return false;
            };
            after = after.max(Some(*version));
        }
        self.stands() && self.latest.cell == answer.cell && after.is_none_or(|after| self.latest.at > after)
    }
}

/// Each question of the work as it stands now, by its name: one pass over the questions, then one over the answers.
pub fn questions(records: &Records) -> BTreeMap<&str, Standing<'_>> {
    crate::index::count_entries((records.questions.len() + records.answers.len()) as u64);
    (entries(records).into_iter())
        .map(|(name, entries)| (name, entries.standing(records)))
        .collect()
}

/// Each question of the work as it stood before the place `before`, by its name: what [`questions`] gives of a copy of
/// the records with only the entries before the place, read of the records themselves. Each question is read through
/// the index kept of the records, by halving its versions and answers at the place, so that the entries of the
/// questions and answers are not read one by one; records the index cannot read before a place so, not in the order of
/// their places or at fault, are read entry by entry, as the walk reads them ([`crate::seen_by`]). Built with debug
/// assertions, as the tests are, what is read is held to what a copy gives.
pub fn questions_before(records: &Records, before: Seq) -> BTreeMap<&str, Standing<'_>> {
    let standing: BTreeMap<&str, Standing<'_>> = records.with_index(|index, checked, _| {
        if !(index.orderly() && checked.result().is_ok()) {
            crate::index::count_entries((records.questions.len() + records.answers.len()) as u64);
            return (entries_of(records, Some(before)).into_iter())
                .map(|(name, entries)| (name, entries.standing(records)))
                .collect();
        }
        (index.question_entries())
            .filter_map(|entries| entries.standing_before(records, before))
            .map(|standing| (standing.latest.name.as_str(), standing))
            .collect()
    });
    #[cfg(debug_assertions)]
    {
        crate::index::uncounted(|| {
            let copy = records.before(before);
            assert!(
                standing == questions(&copy),
                "the questions read before a place differ from those of a copy of the records with only the entries before it"
            );
        });
    }
    standing
}

/// The question a test of an answer looks for an answer to ([`crate::flow::TestKind::Answered`]), as it stands, where
/// it asks about what the test reads ([`Standing::asks_about`]). None where a block it reads has no version, or where
/// the question was never asked, is withdrawn, is another cell's or was last asked before such a version.
pub fn asked_about<'a>(records: &'a Records, answer: &Answer, about: &[Option<Seq>]) -> Option<Standing<'a>> {
    let standing = questions(records).get(answer.question.as_str()).copied()?;
    standing.asks_about(answer, about).then_some(standing)
}

/// The owner's answer that makes a test of an answer hold: the last answer to the latest version of the question it
/// names, which asks about what the test reads ([`asked_about`]), where it takes the option the test names. None where
/// the test does not hold.
pub fn followed<'a>(records: &'a Records, answer: &Answer, about: &[Option<Seq>]) -> Option<&'a Answered> {
    (asked_about(records, answer, about)?.answer).filter(|taken| taken.option == answer.option)
}

/// Where the entries of one question are in the lists of the records.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Entries {
    /// Its versions, by their positions, in the order of the list.
    pub(crate) versions: SharedVec<usize>,
    /// Its latest version: the first of the list at the latest place.
    pub(crate) latest: usize,
    /// The answer to its latest version at the latest place, the last of the list where two share it.
    answer: Option<usize>,
    /// Every answer given to any of its versions, by their positions, in the order of the list: what a reading of the
    /// question as it stood before a place looks back through.
    answers: SharedVec<usize>,
}

impl Entries {
    /// A question first asked by its version at this position of the list.
    pub(crate) fn first(i: usize) -> Entries {
        Entries {
            versions: SharedVec::from(vec![i]),
            latest: i,
            answer: None,
            answers: SharedVec::new(),
        }
    }

    /// Takes in its version at this position of the list, which is its latest where it is at a later place than the
    /// latest so far: an answer to an earlier version is then no answer to it.
    pub(crate) fn version(&mut self, i: usize, records: &Records) {
        self.versions.push(i);
        if records.questions.at(i).at > records.questions.at(self.latest).at {
            self.latest = i;
            self.answer = None;
        }
    }

    /// Takes in the answer at this position of the list, where it answers its latest version and is at a place no
    /// earlier than the answer it has.
    pub(crate) fn answered(&mut self, i: usize, records: &Records) {
        self.answers.push(i);
        let a = records.answers.at(i);
        let to_latest = records.questions.at(self.latest).at == a.version;
        if to_latest && self.answer.is_none_or(|j| a.at >= records.answers.at(j).at) {
            self.answer = Some(i);
        }
    }

    /// The question as it stands, read from the records these positions are in.
    pub(crate) fn standing<'a>(&self, records: &'a Records) -> Standing<'a> {
        Standing {
            latest: records.questions.at(self.latest),
            answer: self.answer.map(|i| records.answers.at(i)),
        }
    }

    /// The question as it stood before the place `before`, where it was asked by then: its latest version before it, and
    /// the last answer to that version before it. Read of records whose lists are each in the order of their places, and
    /// in which an answer comes after the version it answers, as the walk reads them before a place.
    pub(crate) fn standing_before<'a>(&self, records: &'a Records, before: Seq) -> Option<Standing<'a>> {
        let asked = self.versions.partition_point(|&i| records.questions.at(i).at < before);
        let latest = records.questions.at(*self.versions.all().take(asked).last()?);
        let given = self.answers.partition_point(|&i| records.answers.at(i).at < before);
        let answer = (self.answers.all().take(given).iter().rev())
            .map(|&i| records.answers.at(i))
            .take_while(|a| a.at > latest.at)
            .find(|a| a.version == latest.at);
        Some(Standing { latest, answer })
    }
}

/// Where the entries of each question of the work are, by its name: one pass over the questions, then one over the
/// answers, read without counting, as whoever reads them counts every entry: the index as it is built, by hand.
pub(crate) fn entries(records: &Records) -> BTreeMap<&str, Entries> {
    entries_of(records, None)
}

/// Where the entries of each question of the work before the place `before` are, or of all of them where none is
/// given, by its name ([`entries`]).
fn entries_of(records: &Records, before: Option<Seq>) -> BTreeMap<&str, Entries> {
    let read = |at: Seq| before.is_none_or(|before| at < before);
    let mut entries: BTreeMap<&str, Entries> = BTreeMap::new();
    for (i, q) in records
        .questions
        .tail_from(0)
        .iter()
        .enumerate()
        .filter(|(_, q)| read(q.at))
    {
        match entries.get_mut(q.name.as_str()) {
            Some(question) => question.version(i, records),
            None => {
                entries.insert(q.name.as_str(), Entries::first(i));
            }
        }
    }
    for (i, a) in records
        .answers
        .tail_from(0)
        .iter()
        .enumerate()
        .filter(|(_, a)| read(a.at))
    {
        if let Some(question) = entries.get_mut(a.question.as_str()) {
            question.answered(i, records);
        }
    }
    entries
}
