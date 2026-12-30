//! A flow's definition, read and compiled.
//!
//! A flow is written as a directory of TOML files, laid out one thing to a file: `flow.toml` for what belongs to the
//! flow as a whole, and a file for each line, each block of a work's state, each named test and each cell, the cell's
//! saying what it watches, what it only reads, which blocks it may write and which of those every hand-in of it
//! includes. What every flow shares is beside the flows: the engine's own data and what the engine says to every
//! agent. This crate checks a definition and compiles it into the flow the deciding code walks, with what the rest of
//! the engine needs to know of each cell and each block. Compiling is a function of what it is
//! given and touches no disk (principle `decide-purely`); reading a directory into the text of its files, and reading
//! what the engine says to every agent, are the things here that do. It depends on the deciding code and on no other part of the engine
//! (principle `dependencies-one-way`).
//!
//! - [`source`]: the files as they are written, and the reading of a directory.
//! - [`compile`](mod@compile): the checks, their faults, and what a definition compiles to.
//! - [`agents`]: what the engine says to every agent, whatever the flow, as written beside the flows.
//! - [`form`](mod@form): the one form of a return of a line, made of the flow and of what is written beside it.
//! - [`strict`]: the one reader of the TOML files the engine reads into a shape, which names every unknown key of a file.
//! - [`system`]: the system prompt of a line's session, made from those files, which the engine sends and the page
//!   shows.
//! - [`outline`]: what is kept of a version of a flow for reading a work on it later, and how a work's records read
//!   on a later version, through the table of earlier ids.

#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod agents;
pub mod compile;
pub mod form;
pub mod outline;
pub mod source;
pub mod strict;
pub mod system;

pub use compile::{
    ANSWER, Block, COMPLETION_HOLD, CONVERSATION, CardEntry, CardSection, CellSpec, Compiled, EveryAgent, Fault,
    FaultKind, GatherWait, Given, HANDED_IN, Has, Limits, Line, MERGE_FIRST, MergeFirst, PROJECT_NOTICE, QuestionWords,
    Readers, Reminder, Shape, TREE, Taken, WORDS, Watched, Writers, compile,
};
pub use decide::{Test, TestKind};
pub use outline::{Outline, Renumbering, reading};
pub use source::{
    AGE_PLACE, BLOCKS_DIR, BlockPage, CELLS_DIR, COUNT_PLACE, CardFileEntry, CardPart, ChangedBy, DATA_DIR, FLOW_FILE,
    InputKind, Keys, Kind, LINES_DIR, Listed, OF_A_CELL, OWNER, PageWritten, Root, Source, StopsActs, TESTS_DIR, Task,
    Texts, WHEN_TEST, act_file, asks_file, lines, read, rules_file, tree_file, waits_file,
};
