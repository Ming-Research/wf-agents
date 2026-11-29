//! The compile, check by check: each test breaks one rule of a small valid flow and says the faults it is given, as a
//! whole. The tests are kept in modules by subject, so that a new test goes into the module of what it tests.

#[macro_use]
extern crate test_support;

#[path = "../support/mod.rs"]
mod support;

mod blocks;
mod cells;
mod conditions;
mod describes;
mod dialogues;
mod earlier_ids;
mod files;
mod groups;
mod laid_out;
mod levels;
mod must_write;
mod named_by;
mod named_tests;
mod notes;
mod nothing_but;
mod system;
mod takes_main;
mod takes_turn;
mod tools;
mod valid;
mod watching;
