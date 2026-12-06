//! The questions put to the owner and the owner's answers, as they stand (design document `data-and-context`, 32 to
//! 36): what the walk holds a work at a cell for, what the engine says the merge waits for, and what the pages show.
//!
//! A question's versions are the entries written under its name, the latest being what it is now. Its answer is the
//! last answer given to that latest version: one given to an earlier version answers it no more. A question stands
//! until a version withdraws it, and holds its cell while it stands, its cell waits for it, and it has no answer.
//!
//! This module is the one place that rule is written: the walk reads it through its index, which takes each question's
//! entries from `entries` and asks [`Standing`] whether the question holds its cell.

use std::collections::BTreeMap;

use crate::records::{Answered, Questioned, Records};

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
}

/// Each question of the work as it stands now, by its name: one pass over the questions, then one over the answers.
pub fn questions(records: &Records) -> BTreeMap<&str, Standing<'_>> {
    (entries(records).into_iter())
        .map(|(name, entries)| (name, entries.standing(records)))
        .collect()
}

/// Where the entries of one question are in the lists of the records.
#[derive(Debug)]
pub(crate) struct Entries {
    /// Its versions, by their positions, in the order of the list.
    pub(crate) versions: Vec<usize>,
    /// Its latest version: the first of the list at the latest place.
    pub(crate) latest: usize,
    /// The answer to its latest version at the latest place, the last of the list where two share it.
    answer: Option<usize>,
}

impl Entries {
    /// The question as it stands, read from the records these positions are in.
    pub(crate) fn standing<'a>(&self, records: &'a Records) -> Standing<'a> {
        Standing {
            latest: &records.questions[self.latest],
            answer: self.answer.map(|i| &records.answers[i]),
        }
    }
}

/// Where the entries of each question of the work are, by its name: one pass over the questions, then one over the
/// answers.
pub(crate) fn entries(records: &Records) -> BTreeMap<&str, Entries> {
    let mut entries: BTreeMap<&str, Entries> = BTreeMap::new();
    for (i, q) in records.questions.iter().enumerate() {
        match entries.get_mut(q.name.as_str()) {
            Some(question) => {
                question.versions.push(i);
                if q.at > records.questions[question.latest].at {
                    question.latest = i;
                }
            }
            None => {
                let question = Entries {
                    versions: vec![i],
                    latest: i,
                    answer: None,
                };
                entries.insert(q.name.as_str(), question);
            }
        }
    }
    for (i, a) in records.answers.iter().enumerate() {
        let Some(question) = entries.get_mut(a.question.as_str()) else {
            continue;
        };
        let to_latest = records.questions[question.latest].at == a.version;
        if to_latest && question.answer.is_none_or(|j| a.at >= records.answers[j].at) {
            question.answer = Some(i);
        }
    }
    entries
}
