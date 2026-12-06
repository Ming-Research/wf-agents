//! The records of entries the engine keeps for the architect of a project: what in the project needs the architect
//! ([`HAPPENED`]), the owner's words in the talks of the project's items ([`TALKS`]), and what the architects of other
//! projects said to it ([`ARCHITECTS`]). An entry is written into the block of its source of each work of the project's
//! items that has not ended and whose flow keeps that record, which is the work of the project's root, the architect.
//! Each entry is added beside those before it, though it reads as one before it does, since two things may be told in
//! the same words ([`Driver::append`]). The entries of one call are written in one scope of the store, so that a stop
//! keeps all of them or none.
//!
//! An entry of [`TALKS`] is written as the owner says a message in an item's talk, in the same scope of the store as
//! the message, so that a stop keeps both or neither (principle effects-known-as-done). It points to the item and to
//! the message, and copies neither: the message is kept with its item's talk.

use engine::Event;
use flow::agents::fill;
use store::{ItemNumber, WorkNumber};
use work::Time;
use work::talk::Who;

use crate::{Driver, Failed, Fault, Standing, TEXT, Todo, Writing};

/// The source of the record of what in a project needs its architect, one entry for each thing that happened.
pub const HAPPENED: &str = "happened";

/// The source of the record of the owner's words in the talks of a project's items, the root's included, one entry for
/// each message the owner says, in the words of [`TALKS_WORDS`].
pub const TALKS: &str = "talks";

/// The source of the record of what the architects of other projects said to a project's architect, one entry for each
/// thing said, in the words of [`ARCHITECTS_WORDS`].
pub const ARCHITECTS: &str = "architects";

/// The texts the engine fills for an entry of [`TALKS`]: `text`, `{item}` in it the item by its number, and `{message}`
/// the number of the owner's message in the item's talk.
pub const TALKS_WORDS: [&str; 1] = [TEXT];

/// The texts the engine fills for an entry of [`ARCHITECTS`]: `text`, `{project}` in it the project whose architect
/// said it, and `{words}` what it said.
pub const ARCHITECTS_WORDS: [&str; 1] = [TEXT];

/// The owner's message in an item's talk, as an entry of [`TALKS`] points to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Talk {
    /// The project of the item, whose architect is told.
    project: String,
    item: ItemNumber,
    /// The number of the message in the item's talk.
    message: u64,
}

impl Driver {
    /// Adds what a source outside the works tells the project of this name as one entry of that source's record, at the
    /// time the caller's clock gives, and gives what is to be done. It is written into the block of that source of each
    /// work of an item of that project that has not ended, where the block is a record of entries; in practice the work
    /// of the project's root. Unlike [`Driver::outside`], it is written though the block says the same already: each is
    /// an entry of its own, as two things that happened may be told in the same words. A block of the source that is no
    /// record of entries is written nothing, nor is a work of another project's item or of an item of none. Fails only
    /// where the driver is stopped, or stops on it, having kept none of the entry.
    pub fn append(&mut self, now: Time, project: &str, source: &str, content: &str) -> Result<Vec<Todo>, Fault> {
        let said = |_: &flow::Block| content.to_string();
        self.add_entry(now, (project, source), &said)
    }

    /// Tells the architect of the project of this name what the architect of the project `from` said to it, at the time
    /// the caller's clock gives, and gives what is to be done: an entry of [`ARCHITECTS`], in the words its block gives
    /// ([`ARCHITECTS_WORDS`]), written as [`Driver::append`] writes one. Fails only where the driver is stopped, or
    /// stops on it, having kept none of the entry.
    pub fn tell(&mut self, now: Time, project: &str, from: &str, words: &str) -> Result<Vec<Todo>, Fault> {
        let said = |block: &flow::Block| fill(block.writes.must(TEXT), &[("project", from), ("words", words)]);
        self.add_entry(now, (project, ARCHITECTS), &said)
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
        let Event::Talked { who: Who::Owner, .. } = event else {
            return None;
        };
        let held = self.works.get(&work)?;
        Some(Talk {
            project: held.item.project.clone()?,
            item: held.head.item,
            message: work::talk::latest(&held.work) + 1,
        })
    }

    /// Writes the entry of [`TALKS`] that points to the owner's message into the works of the message's project that
    /// keep that record, in the scope of the store opened for the message, and commits the scope, so that both are kept
    /// or neither. Adds what is to be done to `todos`. Where the store fails, the scope is rolled back and the fault
    /// given.
    pub(crate) fn talks_entry(&mut self, now: Time, talk: &Talk, todos: &mut Vec<Todo>) -> Result<(), Fault> {
        let (item, message) = (talk.item.to_string(), talk.message.to_string());
        let said = |block: &flow::Block| fill(block.writes.must(TEXT), &[("item", &item), ("message", &message)]);
        self.entry_in_open_scope(now, (talk.project.as_str(), TALKS), &said, todos)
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
            .and_then(|()| self.entry_in_open_scope(now, (project, source), said, &mut todos));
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
    /// store that is open, and commits the scope. Adds what is to be done to `todos`. Where the store fails, the scope
    /// is rolled back, so that nothing written in it is kept, and the fault is given: the store's, or, where the
    /// rollback fails too, the rollback's, as the store is then not known to be as it was before the scope.
    fn entry_in_open_scope(
        &mut self,
        now: Time,
        at: (&str, &str),
        said: &dyn Fn(&flow::Block) -> String,
        todos: &mut Vec<Todo>,
    ) -> Result<(), Fault> {
        match self.write_outside(now, at, Writing::Entry, said, todos) {
            Ok(_) => self.store.commit_scope().map_err(Fault::Store),
            Err((fault, _)) => match self.store.roll_back_scope() {
                Ok(()) => Err(Fault::Store(fault)),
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
