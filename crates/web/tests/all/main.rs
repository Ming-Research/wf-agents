//! The tests of the crate `web` that use it from outside. They are one test program, which Cargo builds from this file,
//! so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module holds the tests
//! of one part of the crate.

#[macro_use]
extern crate test_support;

mod routes;
mod shared_target;
