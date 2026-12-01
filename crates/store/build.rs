//! Builds the migrations into the program: every file of the repository's `db/migrations/` becomes a migration the
//! store holds, in the byte order of its name (`build_support/migrations.rs`), so that no list of them is written by
//! hand. A directory that holds anything else than migrations named as they should be fails the build. The paths cargo
//! is told to watch are from the package's root, so that two checkouts that share a build directory each watch their own
//! files.

use std::path::PathBuf;

#[path = "build_support/migrations.rs"]
mod migrations;

fn main() {
    println!("cargo::rerun-if-changed=../../db/migrations");
    let Some(manifest) = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from) else {
        panic!("cargo did not say where the package is (CARGO_MANIFEST_DIR)");
    };
    let files = match migrations::list(&manifest.join("../../db/migrations")) {
        Ok(files) => files,
        Err(why) => panic!("{why}"),
    };
    let code = match migrations::generate(&files) {
        Ok(code) => {
            format!("/// The migrations, each by its name and its SQL, in the byte order of the names.\n{code}")
        }
        Err(why) => panic!("{why}"),
    };
    // default: cargo sets `OUT_DIR` for every build script, so the empty path is never taken.
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("migrations.rs");
    if let Err(e) = std::fs::write(&out, code) {
        panic!("{}: {e}", out.display());
    }
}
