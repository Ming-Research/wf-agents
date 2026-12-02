//! The tests of the crate `reading` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module but
//! `support` holds the tests of one part of the crate, and `support` is the helper of the tests of the crate `decide`,
//! which these tests use part of.

#[macro_use]
extern crate test_support;

#[allow(dead_code)]
#[path = "../../../decide/tests/all/support/mod.rs"]
mod support;

mod behind;
mod rest;
mod rest_corners;
mod would_change;
