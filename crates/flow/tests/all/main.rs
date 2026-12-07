//! The tests of the crate `flow` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module but
//! `support` holds the tests of one part of the crate, and `support` holds what several of them share.

#[macro_use]
extern crate test_support;

mod support;

mod agents;
mod compile;
mod every_table;
mod form;
mod most_lines;
mod no_program;
mod one_reader;
mod outline;
mod read;
mod system;
