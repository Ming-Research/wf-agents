//! Builds the page into the crate: every file of the page's build (`client/dist`, which `npm run build` writes in
//! `client/`) becomes a file of `FILES`, which the program gives the server, so that one command serves the page with
//! nothing beside it. The page is part of the program, so a build without it fails and says how to make it; so does a
//! build of a page that is not made from the sources the program is built with (`build_support/stamp.rs`). The checkout is found from where cargo
//! runs this script, not from where it was compiled, and the paths cargo is told to watch are from the package's root,
//! so that two checkouts that share a build directory each watch their own files. What it does is worked out in
//! `build_support/embed.rs`, which the tests hold without a build.

use std::path::PathBuf;

#[path = "build_support/embed.rs"]
mod embed;
#[path = "build_support/stamp.rs"]
mod stamp;
#[path = "build_support/tree.rs"]
mod tree;

fn main() {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let Some(manifest) = manifest else {
        panic!("cargo did not say where the package is (CARGO_MANIFEST_DIR)");
    };
    let embedding = embed::embedding(&manifest);
    for line in &embedding.said {
        println!("{line}");
    }
    let code = match embedding.code {
        Ok(code) => code,
        Err(why) => panic!("{why}"),
    };
    // default: cargo sets `OUT_DIR` for every build script, so the empty path is never taken.
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("page.rs");
    if let Err(e) = std::fs::write(&out, code) {
        panic!("{}: {e}", out.display());
    }
}
