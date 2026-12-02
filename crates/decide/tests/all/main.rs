//! The tests of the crate `decide` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module but
//! `support` holds the tests of one part of the crate, and `support` holds what several of them share.

#[macro_use]
extern crate test_support;

// The helper is shared with the tests of the crates `reading` and `flow`, which use parts these tests do not.
#[allow(dead_code)]
mod support;

mod histories;
mod run;
mod view;
mod walk;
