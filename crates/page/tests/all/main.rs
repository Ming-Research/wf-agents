//! The tests of the crate `page` and of its build script. They are one test program, which Cargo builds from this file
//! (principle 4 of `docs/fast-checks.md`). Each module holds the tests of one part.

#![allow(clippy::disallowed_methods, reason = "tests start programs to make what they test")]
#[macro_use]
extern crate test_support;

mod embedding;
mod real_page;
mod shared_target;

// The build script's own code, which the tests hold to what it should do: it is not part of the crate.
#[path = "../../build_support/embed.rs"]
mod embed;
#[path = "../../build_support/stamp.rs"]
mod stamp;
#[path = "../../build_support/tree.rs"]
mod tree;
