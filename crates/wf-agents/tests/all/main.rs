//! The tests of the crate `wf-agents` that use it from outside. They are one test program, which Cargo builds from this
//! file, so that the crate is linked with its tests once (principle 4 of `docs/fast-checks.md`). Each module holds the
//! tests of one part of the crate.

#![allow(clippy::disallowed_methods, reason = "the tests start programs of their own")]
#[macro_use]
extern crate test_support;

mod build_script;
mod check;
mod definition;
mod deliver;
mod engine;
mod engineer;
mod hook;
mod installing;
mod settings;
mod settings_account;
mod settings_across;
mod settings_faults;
mod situations;
mod system_usage;

/// A directory and everything in it, copied to `to`.
fn copy_all(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("a directory");
    for entry in std::fs::read_dir(from).expect("a directory is read") {
        let path = entry.expect("an entry").path();
        let target = to.join(path.file_name().expect("a name"));
        if path.is_dir() {
            copy_all(&path, &target);
        } else {
            std::fs::copy(&path, &target).expect("the file is copied");
        }
    }
}

// The build script's own code, which the tests hold to what it should do: it is not part of the crate.
#[path = "../../build_support/flows.rs"]
mod flows;
