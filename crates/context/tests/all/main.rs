//! The tests of the crate `context` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module but
//! `support` holds the tests of one part of the crate, and `support` holds what several of them share.

#[macro_use]
extern crate test_support;

mod support;

mod author;
mod engineer;
mod items;
mod kinds;
mod message;
mod needs;
mod queue;
mod resend;
mod witness;
