//! The rules the repository is held to, run by the tests of the workspace on the repository: the guard of defaults
//! (`silent`), the guard of names (`names`), the guard of third-party crates (`third_party`), the guard of test
//! programs (`test_programs`) and the guard of file names (`file_names`). The checks are code of this crate and no test path names them, so a change that only
//! tests may make cannot reach them; each module's tests are its `tests.rs`, which run its check on the repository
//! and on small samples.

#![cfg_attr(
    test,
    allow(clippy::disallowed_methods, reason = "the tests start programs of their own")
)]
#[cfg(test)]
#[macro_use]
extern crate test_support;

pub mod file_names;
pub mod names;
pub mod silent;
pub mod test_programs;
pub mod third_party;
mod white_space;

use std::path::{Path, PathBuf};

/// The repository's root.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}
