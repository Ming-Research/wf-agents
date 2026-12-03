//! The tests of the crate `carry` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module holds the
//! tests of one part of the crate.

#![allow(clippy::disallowed_methods, reason = "tests start programs to make what they test")]
#[macro_use]
extern crate test_support;

mod cost;
mod gate;
mod logins;
mod real;
mod settings_reading;
mod workflows;
