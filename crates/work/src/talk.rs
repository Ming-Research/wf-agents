//! The talk between the owner and the architect in the work's item (decision
//! an-items-talk-is-the-owners-and-the-architects-alone): each message said in it, at a place of its own in the order of
//! what happened to the work, so that what is new to the owner in the item and the place the owner cleared up to read a
//! message as they read every other entry. The deciding code is not given the talk, and no cell reads it.
//!
//! A message is numbered within the talk, counting from one, and says how far into the talk its speaker had read when
//! they said it (`after`): it answers the other's messages numbered `after` or lower. When it was said is the time of the
//! thing that happened its place belongs to ([`Work::time_of`]).

use decide::{Seq, SharedMap};
use serde::{Deserialize, Serialize};

use crate::{Way, Work};

/// Who says something in a talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Who {
    Owner,
    Architect,
}

impl Who {
    /// The one the other side of the talk is.
    pub fn other(self) -> Who {
        match self {
            Who::Owner => Who::Architect,
            Who::Architect => Who::Owner,
        }
    }
}

/// A message said in the item's talk, by whom, as having read the talk up to the message numbered `after` (none, 0).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Talked {
    /// The place of the entry in the order of what happened to the work.
    pub at: Seq,
    /// Its number within the talk, counting from one.
    pub n: u64,
    pub who: Who,
    pub after: u64,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<ItemQuestion>,
}

/// A question in the item's talk, with options and a recommendation counted from one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemQuestion {
    pub version: u64,
    pub ask: String,
    pub options: Vec<ItemOption>,
    pub recommends: u64,
    pub why: String,
    /// The mark that reserves release, for a start decision or a replacement of a marked request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pause: Option<Seq>,
}

/// A choice's words and the action the engine takes when it is selected.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemOption {
    #[serde(flatten)]
    pub way: Way,
    #[serde(default, skip_serializing_if = "ChoiceAction::records")]
    pub action: ChoiceAction,
}

impl From<Way> for ItemOption {
    fn from(way: Way) -> Self {
        Self {
            way,
            action: ChoiceAction::Record,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChoiceAction {
    #[default]
    Record,
    Resume,
    KeepPaused,
    Cancel,
}

impl ChoiceAction {
    pub fn records(&self) -> bool {
        *self == Self::Record
    }
}

/// The owner chose this option of a question in the item's talk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemAnswer {
    pub at: Seq,
    pub message: u64,
    pub version: u64,
    pub option: u64,
}

/// What the item still asks and the choices it has received, indexed by talk message. Rebuilt as the records are read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Questions {
    pending: SharedMap<u64, ()>,
    answered: SharedMap<u64, ItemAnswer>,
}

/// Adds a talk message and indexes a question where the message asks one.
pub fn keep_message(work: &mut Work, message: Talked) {
    if message.question.is_some() {
        work.talk_questions.pending.insert(message.n, ());
    }
    work.talked.push(message);
}

/// Adds a choice and clears the wait for its question.
pub fn keep_answer(work: &mut Work, answer: ItemAnswer) {
    work.talk_questions.answered.insert(answer.message, answer);
    work.talk_questions.pending.remove(&answer.message);
    work.item_answers.push(answer);
}

/// The unanswered questions, oldest first. Reading them steps past ordinary talk and answered questions.
pub fn pending(work: &Work) -> impl Iterator<Item = (u64, &ItemQuestion)> {
    work.talk_questions
        .pending
        .iter()
        .map(|(&message, ())| (message, question(work, message).expect("indexed item question is kept")))
}

/// The number of the latest message of the work's talk; none, 0.
pub fn latest(work: &Work) -> u64 {
    // default: a talk with no message has latest number zero, documented as none.
    work.talked.last().map_or(0, |message| message.n)
}

/// The question asked in this message, if the talk holds one there.
pub fn question(work: &Work, message: u64) -> Option<&ItemQuestion> {
    // default: a message outside the list's index range cannot name a question it holds.
    let position = usize::try_from(message.checked_sub(1)?).ok()?;
    let asked = work.talked.get(position)?;
    if asked.n != message {
        return None;
    }
    asked.question.as_ref()
}

/// The recorded answer to the question at this message and version.
pub fn answer(work: &Work, message: u64, version: u64) -> Option<&ItemAnswer> {
    work.talk_questions
        .answered
        .get(&message)
        .filter(|answer| answer.version == version)
}

/// Whether the marked pause still bounds this question.
pub fn pause_stands(work: &Work, pause: Seq) -> bool {
    decide::owner_hold(&work.records).is_some_and(|marked| marked.at == pause)
        && work.records.reopens.last().is_none_or(|reopened| *reopened < pause)
}

/// The open choice attached to the current marked pause, if one stands.
pub fn pause_question(work: &Work) -> Option<(u64, &ItemQuestion)> {
    let pause = decide::owner_hold(&work.records)?.at;
    let message = decide::owner_wait_disposition(&work.records, pause)?.item_question?;
    let question = question(work, message)?;
    (pause_stands(work, pause) && answer(work, message, question.version).is_none()).then_some((message, question))
}

/// The open choice that controls release of the current pause, if one does.
pub fn start_question(work: &Work) -> Option<u64> {
    let (message, question) = pause_question(work)?;
    question.controls_start().then_some(message)
}

/// What a fresh, exact answer would do, for the caller that checks and applies its effects.
pub fn action_of_answer(work: &Work, message: u64, version: u64, option: u64) -> Option<ChoiceAction> {
    let question = question(work, message)?;
    if question.version != version
        || answer(work, message, version).is_some()
        || question.pause.is_some_and(|pause| !pause_stands(work, pause))
    {
        return None;
    }
    Some(question.option(option)?.action)
}

impl ItemQuestion {
    /// The option of this number, counting from one.
    pub fn option(&self, option: u64) -> Option<&ItemOption> {
        // default: an option outside the list's index range cannot name one of these ways.
        let index = usize::try_from(option.checked_sub(1)?).ok()?;
        self.options.get(index)
    }

    pub fn controls_start(&self) -> bool {
        self.options.iter().any(|option| !option.action.records())
    }
}
