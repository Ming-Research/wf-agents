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

use std::collections::{BTreeMap, BTreeSet};

use crate::flow::{Answer, CellId, Flow};
use crate::records::{Answered, Questioned, Records, RunId, Seq};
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

/// Each question of the work that stands with no answer to its latest version, by its name, as the records stand or as
/// they stood before the place given: read through the index kept of the records, of the questions it keeps as not
/// answered now and, before a place, those asked or answered since it, each question counted as read, not of every
/// question the work asked. Records the index cannot read before a place so, not in the order of their places or at
/// fault, are read entry by entry, as [`questions_before`] reads them.
pub fn unanswered(records: &Records, before: Option<Seq>) -> BTreeMap<&str, Standing<'_>> {
    records.with_index(|index, checked, _| {
        let names: BTreeSet<&str> = match before {
            None => index.unanswered_names().collect(),
            Some(before) if index.orderly() && checked.result().is_ok() => {
                let asked = records.questions.since(before, |q| q.at);
                let answered = records.answers.since(before, |a| a.at);
                (index.unanswered_names())
                    .chain(asked.iter().map(|q| q.name.as_str()))
                    .chain(answered.iter().map(|a| a.question.as_str()))
                    .collect()
            }
            Some(before) => {
                crate::index::count_entries((records.questions.len() + records.answers.len()) as u64);
                return (entries_of(records, Some(before)).into_iter())
                    .map(|(name, entries)| (name, entries.standing(records)))
                    .filter(|(_, standing)| standing.unanswered())
                    .collect();
            }
        };
        crate::index::count_entries(names.len() as u64);
        (names.into_iter())
            .filter_map(|name| {
                let entries = index.question_of(name)?;
                match before {
                    Some(before) => entries.standing_before(records, before),
                    None => Some(entries.standing(records)),
                }
            })
            .filter(Standing::unanswered)
            .map(|standing| (standing.latest.name.as_str(), standing))
            .collect()
    })
}

/// The question of this name as the records stand or as they stood before the place given, read through the index
/// kept of the records and counted as one read; none where it was not asked by then. Records the index cannot read
/// before a place so are read entry by entry, as [`questions_before`] reads them.
pub fn question<'a>(records: &'a Records, name: &str, before: Option<Seq>) -> Option<Standing<'a>> {
    records.with_index(|index, checked, _| match before {
        Some(before) if !(index.orderly() && checked.result().is_ok()) => {
            crate::index::count_entries((records.questions.len() + records.answers.len()) as u64);
            let entries = entries_of(records, Some(before)).remove(name)?;
            Some(entries.standing(records))
        }
        _ => {
            let entries = index.question_of(name)?;
            crate::index::count_entries(1);
            match before {
                Some(before) => entries.standing_before(records, before),
                None => Some(entries.standing(records)),
            }
        }
    })
}

/// The latest version of the question of this name that asked it, and the last answer to that version, where it has one:
/// what a question its latest version withdraws last asked. None where no version of it asked. Read through the index
/// kept of the records, of this question's entries alone.
pub fn last_asked<'a>(records: &'a Records, name: &str) -> Option<(&'a Questioned, Option<&'a Answered>)> {
    records.with_index(|index, _, _| {
        let entries = index.question_of(name)?;
        crate::index::count_entries((entries.versions.len() + entries.answers.len()) as u64);
        let asked = (entries.versions.iter())
            .map(|&i| records.questions.at(i))
            .filter(|version| !version.withdrawn)
            .max_by_key(|version| version.at)?;
        let answer = (entries.answers.iter())
            .map(|&i| records.answers.at(i))
            .filter(|answer| answer.version == asked.at)
            .max_by_key(|answer| answer.at);
        Some((asked, answer))
    })
}

/// The version of the question of this name from which it has asked what its latest version asks: back from the latest,
/// the earliest of the versions before it that each asks as the one after it does (`alike`, which reads what a version
/// asks), with none of them withdrawn or answered; the latest where the one before it is not such. A version answered
/// or withdrawn ends the walk, for a question asked again after either asks the owner anew. None where it was never
/// asked. Read through the index kept of the records, of this question's entries alone.
pub fn asked_alike_since<'a>(
    records: &'a Records,
    name: &str,
    alike: impl Fn(&Questioned, &Questioned) -> bool,
) -> Option<&'a Questioned> {
    records.with_index(|index, _, _| {
        let entries = index.question_of(name)?;
        crate::index::count_entries((entries.versions.len() + entries.answers.len()) as u64);
        let latest = records.questions.at(entries.latest);
        let answered: BTreeSet<Seq> = (entries.answers.iter())
            .map(|&i| records.answers.at(i).version)
            .collect();
        let mut versions: Vec<&Questioned> = (entries.versions.iter())
            .map(|&i| records.questions.at(i))
            .filter(|version| version.at < latest.at)
            .collect();
        versions.sort_by_key(|version| version.at);
        let mut first = latest;
        for version in versions.into_iter().rev() {
            if version.withdrawn || answered.contains(&version.at) || !alike(version, first) {
                break;
            }
            first = version;
        }
        Some(first)
    })
}

/// The questions of the work, as they stood before the place `before`, that stood unanswered then, or whose latest
/// version had an answer at the place `since` or after it: what a cell given its questions as those open and newly
/// answered is given of them (`open_and_newly_answered`), `since` being the version of them the cell last worked from.
/// Read through the index kept of the records: the questions not answered then ([`unanswered`]), and those the answers
/// from `since` on name, so that what is read grows with the questions open and the answers new to the cell. Where the
/// cell worked from no version, every answer before the place is read.
pub fn open_or_answered_since(records: &Records, before: Seq, since: Option<Seq>) -> BTreeMap<&str, Standing<'_>> {
    let mut standing = unanswered(records, Some(before));
    // default: a cell that worked from no version of its questions is given every answer as new.
    let since = since.unwrap_or(Seq(0));
    let answers = records.answers.since(since, |a| a.at);
    let named: BTreeSet<&str> = (answers.iter())
        .filter(|a| a.at < before)
        .map(|a| a.question.as_str())
        .collect();
    for name in named {
        if let Some(question) = question(records, name, Some(before)) {
            standing.insert(question.latest.name.as_str(), question);
        }
    }
    standing
}

/// The places of the entries a cell given its questions as those open and answered is given (`open_and_answered`), as
/// the records stood before the place `before`, in order: of each question, its latest version, and each version of it
/// that was answered, with the last answer to it. A version asked anew or withdrawn over before it was answered is in
/// none of them. Every entry of the questions is read, as the kind gives every answer of the work.
pub fn open_and_answered(records: &Records, before: Seq) -> BTreeSet<Seq> {
    crate::index::count_entries((records.questions.len() + records.answers.len()) as u64);
    let mut given = BTreeSet::new();
    for entries in entries_of(records, Some(before)).into_values() {
        given.insert(records.questions.at(entries.latest).at);
        // The last answer to each version, by the version's place.
        let mut last: BTreeMap<Seq, Seq> = BTreeMap::new();
        for &i in entries.answers.all().iter() {
            let answer = records.answers.at(i);
            let at = last.entry(answer.version).or_insert(answer.at);
            *at = answer.at.max(*at);
        }
        given.extend(last.into_iter().flat_map(|(version, answer)| [version, answer]));
    }
    given
}

/// Whether the version of a question written by the entry at this place is one the engine asked that was answered
/// before the place `before`, or by now where none is given.
pub fn engine_asked_and_answered(records: &Records, at: Seq, before: Option<Seq>) -> bool {
    let asked = records.questions.since(at, |q| q.at);
    if !asked.iter().next().is_some_and(|q| q.at == at && q.engine) {
        return false;
    }
    let answers = records.answers.since(at, |a| a.at);
    answers
        .iter()
        .any(|a| a.version == at && before.is_none_or(|before| a.at < before))
}

/// How the cell stands to a question as it stands: whether it is the cell's own, which the cell's agent asked, or one an
/// agent of a cell on its line asked ([`crate::run::Asked`]), whether it stands, and whether it stands unanswered. A
/// question the engine asked is no agent's.
pub(crate) fn asked_of(flow: &Flow, cell: &CellId, standing: Standing<'_>) -> crate::run::Asked {
    let asked_by = &standing.latest.cell;
    let by_agent = !standing.latest.engine;
    crate::run::Asked {
        own: by_agent && asked_by == cell,
        of_line: by_agent && flow.same_line(asked_by, cell),
        stands: standing.stands(),
        unanswered: standing.unanswered(),
    }
}

/// How the run's cell stands to the question of this name, as the records stand, as a return of the run is checked
/// ([`asked_of`]); read through the index kept of the records. None where no question has the name, or the run never
/// started.
pub fn asked_of_run(flow: &Flow, records: &Records, run: RunId, name: &str) -> Option<crate::run::Asked> {
    let cell = &records.started_of(run)?.cell;
    Some(asked_of(flow, cell, records.standing_of(name)?))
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
