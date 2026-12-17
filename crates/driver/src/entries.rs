//! The records of entries the engine keeps for the architect of a project: what in the project needs the architect
//! ([`HAPPENED`]), the owner's words in the talks of the project's items ([`TALKS`]), and what the architects of other
//! projects and the overseer said to it ([`ARCHITECTS`]). An entry is written into the block of its source of each work
//! of the project's items that has not ended and whose flow keeps that record, which is the work of the project's root,
//! the architect. Each entry is added beside those before it, though it reads as one before it does, since two things
//! may be told in the same words ([`Driver::append`]). The entries of one call are written in one scope of the store,
//! so that a stop keeps all of them or none.
//!
//! An entry of [`TALKS`] is written as the owner says a message in an item's talk, in the same scope of the store as
//! the message, so that a stop keeps both or neither (principle effects-known-as-done). It points to the item and to
//! the message, and copies neither: the message is kept with its item's talk.
//!
//! An entry of [`ARCHITECTS`] that carries the overseer's words is written in the same scope of the store as the words
//! are kept among the overseer's messages, which say how far the overseer had read the project's requests, so that a
//! stop keeps both or neither ([`Driver::tell`]).

use engine::Event;
use flow::agents::fill;
use store::{ItemNumber, WorkNumber};
use work::talk::Who;
use work::{Actor, Time};

use crate::{Driver, Failed, Fault, Held, Standing, TEXT, Todo, Writing};

/// The source of the record of what in a project needs its architect, one entry for each thing that happened.
pub const HAPPENED: &str = "happened";

/// The engine's record of current owner waits handed to a project's architect.
pub const OWNER_WAITS: &str = "owner_waits";

/// The source of the record of the owner's words in the talks of a project's items, the root's included, one entry for
/// each message the owner says, in the words of [`TALKS_WORDS`].
pub const TALKS: &str = "talks";

/// The source of the record of what the architects of other projects and the overseer said to a project's architect,
/// one entry for each thing said, in the words of [`ARCHITECTS_WORDS`].
pub const ARCHITECTS: &str = "architects";

/// The text the engine fills for an entry of [`ARCHITECTS`] that carries the overseer's words: `{words}` in it what the
/// overseer said.
pub const OVERSEER_TEXT: &str = "overseer";

/// The texts the engine fills for an entry of [`TALKS`]: `text`, `{item}` in it the item by its number, and `{message}`
/// the number of the owner's message in the item's talk.
pub const TALK_ANSWER: &str = "answer";
pub const TALK_ANSWER_DETAILS: &str = "answer_details";
pub const TALK_ANSWER_UNAVAILABLE: &str = "answer_unavailable";
pub const TALKS_WORDS: [&str; 7] = [
    TEXT,
    TALK_ANSWER,
    TALK_ANSWER_DETAILS,
    TALK_ANSWER_UNAVAILABLE,
    "answer_resume",
    "answer_keep_paused",
    "answer_cancel",
];

/// The texts the engine fills for an entry of [`ARCHITECTS`]: `text`, `{project}` in it the project whose architect
/// said it, and `{words}` what it said; and [`OVERSEER_TEXT`], for what the overseer said.
pub const ARCHITECTS_WORDS: [&str; 2] = [TEXT, OVERSEER_TEXT];

/// Who tells a project's architect something from outside its works ([`Driver::tell`]): the architect of the project of
/// this name; or the overseer, the session outside the engine that does for the projects' architects what they cannot,
/// with who said its words, and the latest of the project's messages with the overseer it had read as it said them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sayer<'a> {
    Architect(&'a str),
    Overseer { by: &'a Actor, after: u64 },
}

/// What came of telling a project's architect something: the number the overseer's words took among its messages with
/// the project's architect, none of another architect's words, which those messages do not keep; and what is to be
/// done.
#[derive(Clone, Debug)]
pub struct Told {
    pub message: Option<u64>,
    pub todos: Vec<Todo>,
}

/// The owner's message in an item's talk, as an entry of [`TALKS`] points to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Talk {
    /// The project of the item, whose architect is told.
    project: String,
    item: ItemNumber,
    /// The number of the message in the item's talk.
    message: u64,
    /// The question version and selected option, where the entry reports an answer.
    answer: Option<(u64, u64)>,
}

impl Driver {
    /// Adds what a source outside the works tells the project of this name as one entry of that source's record, at the
    /// time the caller's clock gives, and gives what is to be done. It is written into the block of that source of each
    /// work of an item of that project that has not ended, where the block is a record of entries; in practice the work
    /// of the project's root. Unlike [`Driver::outside`], it is written though the block says the same already: each is
    /// an entry of its own, as two things that happened may be told in the same words. A block of the source that is no
    /// record of entries is written nothing, nor is a work of another project's item or of an item of none.
    /// [`OWNER_WAITS`] is written by the driver alone. Fails only where the driver is stopped, or stops on it, having
    /// kept none of the entry.
    pub fn append(&mut self, now: Time, project: &str, source: &str, content: &str) -> Result<Vec<Todo>, Fault> {
        if source == OWNER_WAITS {
            return Ok(Vec::new());
        }
        let said = |_: &flow::Block| content.to_string();
        self.add_entry(now, (project, source), &said)
    }

    /// Tells the architect of the project of this name what `sayer` said to it, at the time the caller's clock gives:
    /// an entry of [`ARCHITECTS`], in the words its block gives for the sayer ([`ARCHITECTS_WORDS`]), written into each
    /// work of the project that keeps that record, as [`Driver::append`] writes one. The overseer's words are kept
    /// among its messages with the project's architect too, in the same scope of the store, so that both are kept or
    /// neither, and the number they took is given with what is to be done. Refused, nothing being kept, where no work
    /// of the project keeps the record, so that nobody would be told; and, of the overseer's words, where they say the
    /// overseer read past the project's latest message. Fails where the driver is stopped, or stops on it, having kept
    /// none of it.
    pub fn tell(&mut self, now: Time, project: &str, sayer: Sayer<'_>, words: &str) -> Result<Told, Failed> {
        let by = match sayer {
            Sayer::Architect(_) => None,
            Sayer::Overseer { by, .. } => Some(by),
        };
        let scoped = self.open_watch_by(by)?;
        let done = self.tell_in_scope(now, project, sayer, words);
        self.close_watch(scoped, done)
    }

    /// [`Driver::tell`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn tell_in_scope(&mut self, now: Time, project: &str, sayer: Sayer<'_>, words: &str) -> Result<Told, Failed> {
        self.going()?;
        let said = |block: &flow::Block| match sayer {
            Sayer::Architect(from) => fill(block.writes.must(TEXT), &[("project", from), ("words", words)]),
            Sayer::Overseer { .. } => fill(block.writes.must(OVERSEER_TEXT), &[("words", words)]),
        };
        if self.keeping(project, ARCHITECTS, &said).is_empty() {
            return Err(Failed::NoArchitect(project.to_string()));
        }
        if let Err(fault) = self.store.open_scope() {
            return Err(self.stop(Fault::Store(fault), false));
        }
        // The overseer's words are kept first, so that words refused for what they say was read leave nothing written
        // to any work, and the scope is given up with nothing in it.
        let message = match sayer {
            Sayer::Architect(_) => None,
            Sayer::Overseer { by, after } => match self.store.keep_overseer_words((project, by), after, words, now) {
                Ok(Ok(number)) => Some(number),
                Ok(Err(past)) => {
                    if let Err(fault) = self.store.roll_back_scope() {
                        return Err(self.stop(Fault::Store(fault), false));
                    }
                    return Err(Failed::NotRead {
                        after: past.after,
                        latest: past.latest,
                    });
                }
                Err(fault) => {
                    let fault = match self.store.roll_back_scope() {
                        Ok(()) => Fault::Store(fault),
                        Err(rolled) => Fault::Store(rolled),
                    };
                    return Err(self.stop(fault, false));
                }
            },
        };
        let mut todos = Vec::new();
        if let Err(fault) = self.entry_in_open_scope(now, (project, ARCHITECTS), Writing::Entry, &said, &mut todos) {
            return Err(self.stop(fault, false));
        }
        match self.filled(now, todos) {
            Ok(todos) => Ok(Told { message, todos }),
            // What was said is kept, and the driver stopped on what followed from it.
            Err(fault) => Err(Failed::Stopped { fault, kept: true }),
        }
    }

    /// Each work of the project of this name that has not ended and keeps the record of the source, with the entry
    /// that record is written for what `said` makes of its definition: where [`Driver::append`] writes an entry.
    pub(crate) fn keeping(
        &self,
        project: &str,
        source: &str,
        said: &dyn Fn(&flow::Block) -> String,
    ) -> Vec<(WorkNumber, decide::BlockId, String)> {
        (self.works.iter())
            .filter(|(_, held)| held.standing == Standing::Going && held.item.project.as_deref() == Some(project))
            .filter_map(|(number, held)| {
                let (block, declared) = record_of(&held.flow, source)?;
                Some((*number, block.clone(), said(declared)))
            })
            .collect()
    }

    /// Of what happened to a work, the owner's message in its item's talk, where the item is of a project: what the
    /// entry of [`TALKS`] that tells the project's architect of it points to. None of anything else, of the architect's
    /// own messages, and of a message in the talk of an item of no project.
    pub(crate) fn talked(&self, work: WorkNumber, event: &Event) -> Option<Talk> {
        let held = self.works.get(&work)?;
        let (message, answer) = match *event {
            Event::Talked { who: Who::Owner, .. } => (work::talk::latest(&held.work) + 1, None),
            Event::AnsweredInTalk {
                message,
                version,
                option,
            } if work::talk::answer(&held.work, message, version).is_none() => (message, Some((version, option))),
            _ => return None,
        };
        Some(Talk {
            project: held.item.project.clone()?,
            item: held.head.item,
            message,
            answer,
        })
    }

    /// Saves the item and the notice recipients before an answer changes them. Some of their live call results exist
    /// only in memory, so reloading from the store after a rollback would lose them.
    pub(super) fn copies_for_talk_answer(&self, item_work: WorkNumber, talk: &Talk) -> Vec<(WorkNumber, Held)> {
        self.works
            .iter()
            .filter(|&(&number, held)| {
                number == item_work
                    || (held.standing == Standing::Going
                        && held.item.project.as_deref() == Some(talk.project.as_str())
                        && record_of(&held.flow, TALKS).is_some())
            })
            .map(|(&number, held)| (number, held.clone()))
            .collect()
    }

    /// Restores the participants and their scheduling state after the answer's store scope rolled back.
    pub(super) fn restore_talk_answer(&mut self, before: Vec<(WorkNumber, Held)>) {
        if !before.is_empty() {
            for (number, held) in before {
                self.works.insert(number, held);
            }
            self.held_all_anew();
        }
    }

    /// Writes the entry of [`TALKS`] that points to the owner's words or choice, in the scope opened for the action.
    /// A choice requires the entry to be kept in the same transaction. Where that fails, the action is rolled back.
    /// Adds what is to be done to `todos` on success.
    pub(crate) fn talks_entry(&mut self, now: Time, talk: &Talk, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let (item, message) = (talk.item.to_string(), talk.message.to_string());
        let said = |block: &flow::Block| match talk.answer {
            Some((version, option)) => fill(
                block.writes.must(TALK_ANSWER),
                &[
                    ("item", &item),
                    ("message", &message),
                    ("version", &version.to_string()),
                    ("option", &option.to_string()),
                ],
            ),
            None => fill(block.writes.must(TEXT), &[("item", &item), ("message", &message)]),
        };
        let writing = if talk.answer.is_some() {
            Writing::RequiredEntry
        } else {
            Writing::Entry
        };
        self.entry_in_open_scope(now, (talk.project.as_str(), TALKS), writing, &said, todos)
    }

    /// Rolls back the scope of the store opened for what happened, where `scoped` says one was, so that nothing written
    /// in it is kept, and gives why what happened did not go through. Where the store cannot roll it back, the driver
    /// stops on that fault, having kept nothing.
    pub(crate) fn unscoped(&mut self, scoped: bool, failed: Failed) -> Failed {
        if scoped && let Err(fault) = self.store.roll_back_scope() {
            return self.stop(Fault::Store(fault), false);
        }
        failed
    }

    /// Adds one entry of the record of the source to the project's works that keep it, as [`Driver::append`] says, in
    /// one scope of the store; each block is written what `said` makes of its definition. Gives what is to be done.
    fn add_entry(
        &mut self,
        now: Time,
        (project, source): (&str, &str),
        said: &dyn Fn(&flow::Block) -> String,
    ) -> Result<Vec<Todo>, Fault> {
        let scoped = self.open_watch(None)?;
        let done = self.add_entry_in_scope(now, (project, source), said);
        self.close_watch_of_fault(scoped, done)
    }

    /// [`Driver::add_entry`], within the scope of the store its call opened ([`Driver::open_watch`]).
    fn add_entry_in_scope(
        &mut self,
        now: Time,
        (project, source): (&str, &str),
        said: &dyn Fn(&flow::Block) -> String,
    ) -> Result<Vec<Todo>, Fault> {
        if let Some(fault) = &self.fault {
            return Err(fault.clone());
        }
        let mut todos = Vec::new();
        let written = (self.store.open_scope().map_err(Fault::Store))
            .and_then(|()| self.entry_in_open_scope(now, (project, source), Writing::Entry, said, &mut todos));
        match written {
            Ok(()) => self.filled(now, todos),
            // Nothing of the entry is kept: said again, it is written once.
            Err(fault) => {
                self.stop(fault.clone(), false);
                Err(fault)
            }
        }
    }

    /// Writes one entry of the record of the source into each work of the project that keeps it, in the scope of the
    /// store that is open, and commits the scope. Adds what is to be done to `todos`. On failure, rolls back the
    /// scope and gives the fault, or the rollback's fault if the store could not restore the former state.
    fn entry_in_open_scope(
        &mut self,
        now: Time,
        at: (&str, &str),
        writing: Writing,
        said: &dyn Fn(&flow::Block) -> String,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        match self.write_outside(now, at, writing, said, todos) {
            Ok(_) => self.store.commit_scope().map_err(Fault::Store),
            Err((fault, _)) => match self.store.roll_back_scope() {
                Ok(()) => Err(fault),
                Err(rolled) => Err(Fault::Store(rolled)),
            },
        }
    }
}

/// The flow's block that is the record of entries of the source, with its definition, where it has one.
fn record_of<'f>(flow: &'f flow::Compiled, source: &str) -> Option<(&'f decide::BlockId, &'f flow::Block)> {
    (flow.blocks.iter())
        .find(|(block, declared)| declared.writers.outside.as_deref() == Some(source) && flow.flow.adds_entries(block))
}
