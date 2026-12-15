//! The tests of the crate `carry` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module holds the
//! tests of one part of the crate.

#![allow(clippy::disallowed_methods, reason = "the tests start programs of their own")]
#[macro_use]
extern crate test_support;

mod cost;
mod gate;
mod logins;
mod profile;
mod real;
mod settings_reading;
mod usage_read;
mod workflows;
