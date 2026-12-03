//! What the build script of `wf-agents` tells cargo, and where it reads the flows from, worked out apart from cargo, so
//! that the tests hold its decisions without a build. The script then builds every file of that directory into the
//! program (`tree.rs` of the crate `page`, whose tests hold how).

use std::path::{Path, PathBuf};

/// What the script tells cargo and the directory of the flows it builds in.
pub struct Carrying {
    /// Each line it says to cargo, in order: what cargo is to watch, and the commit the program says.
    pub said: Vec<String>,
    /// The directory whose files become the program's flows.
    pub flows: PathBuf,
}

/// What the script of the package at `manifest` does with the checkout around it: it watches the checkout's path
/// (`WF_CHECKOUT`), the checkout's `flow/` by a path from the package's root, and the commit the installation gives
/// (`WF_BUILD_COMMIT`), and gives the program `commit` as the one it was built from (`WF_COMMIT`).
pub fn carrying(manifest: &Path, commit: &str) -> Carrying {
    Carrying {
        said: vec![
            "cargo::rerun-if-env-changed=WF_CHECKOUT".to_string(),
            "cargo::rerun-if-changed=../../flow".to_string(),
            "cargo::rerun-if-env-changed=WF_BUILD_COMMIT".to_string(),
            format!("cargo::rustc-env=WF_COMMIT={commit}"),
        ],
        flows: manifest.join("../../flow"),
    }
}
