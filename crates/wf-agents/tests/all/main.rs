//! The tests of the crate `wf-agents` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module holds the
//! tests of one part of the crate.

#[macro_use]
extern crate test_support;

mod build_script;
mod check;
mod deliver;
mod engine;
mod engineer;
mod settings;
mod settings_across;
mod settings_faults;
mod situations;

// The build script's own code, which the tests hold to what it should do: it is not part of the crate.
#[path = "../../build_support/flows.rs"]
mod flows;
