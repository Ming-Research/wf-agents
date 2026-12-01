//! Builds the page into the crate: every file of the page's build (`client/dist`, which `npm run build` writes in
//! `client/`) becomes a file the program carries, so that one command serves the page with nothing beside it. A build
//! without the page's build fails and says how to make it; so does a build of a page that is not made from the sources
//! the program is built with (`build_support/stamp.rs`). Only a build that is told `WF_BUILD_PAGE=none` carries no page,
//! and the crate then says it has none; a release build refuses to be told so. The checkout is found from where cargo
//! runs this script, not from where it was compiled, and the paths cargo is told to watch are from the package's root,
//! so that two checkouts that share a build directory each watch their own files.

use std::path::{Path, PathBuf};

#[path = "build_support/stamp.rs"]
mod stamp;
#[path = "build_support/tree.rs"]
mod tree;

/// The stamp `npm run build` writes into the page's files, which is not part of the page.
const STAMP: &str = "source.sha256";

fn main() {
    let manifest = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let Some(manifest) = manifest else {
        panic!("cargo did not say where the package is (CARGO_MANIFEST_DIR)");
    };
    println!("cargo::rerun-if-env-changed=WF_CHECKOUT");
    println!("cargo::rerun-if-env-changed=WF_BUILD_PAGE");
    let code = match std::env::var("WF_BUILD_PAGE") {
        Err(std::env::VarError::NotPresent) => with_page(&manifest.join("../../client")),
        Ok(asked) if asked == "none" => without_page(),
        Ok(asked) => panic!("WF_BUILD_PAGE is {asked:?}: it is `none`, for a program without the page, or not set"),
        Err(e) => panic!("WF_BUILD_PAGE: {e}"),
    };
    // default: cargo sets `OUT_DIR` for every build script, so the empty path is never taken.
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default()).join("page.rs");
    if let Err(e) = std::fs::write(&out, code) {
        panic!("{}: {e}", out.display());
    }
}

/// The page built in: its files, each watched by the sources its stamp names.
fn with_page(client: &Path) -> String {
    let dist = client.join("dist");
    println!("cargo::rerun-if-changed=../../client/dist");
    if !dist.join("index.html").is_file() {
        panic!(
            "{} has no index.html: build the page first, with `npm ci` and `npm run build` in client/",
            dist.display()
        );
    }
    let stamped = match std::fs::read_to_string(dist.join(STAMP)) {
        Ok(stamped) => stamped,
        Err(e) => panic!(
            "{}: {e}; the page was not built by `npm run build`, or by one that leaves it: {}",
            dist.join(STAMP).display(),
            stamp::MEND
        ),
    };
    let sources = match stamp::check(client, &stamped) {
        Ok(sources) => sources,
        Err(why) => panic!("{why}"),
    };
    for source in sources {
        println!("cargo::rerun-if-changed=../../client/{source}");
    }
    let files = match tree::read_tree(&dist) {
        Ok(files) => files.into_iter().filter(|(name, _)| name != STAMP).collect::<Vec<_>>(),
        Err(why) => panic!("{why}"),
    };
    match tree::generate(&files, "FILES") {
        Ok(code) => format!(
            "/// The page's files, by their path under the page's root.\n{code}\
             /// The page built in.\npub const PAGE: Option<&[(&str, &[u8])]> = Some(FILES);\n"
        ),
        Err(why) => panic!("{why}"),
    }
}

/// No page built in. Cargo names the profile a build is of, or the one it is made from, in `PROFILE`: `release` for
/// the program an installation runs.
fn without_page() -> String {
    match std::env::var("PROFILE") {
        Ok(profile) if profile != "release" => {}
        Ok(_) => panic!("WF_BUILD_PAGE=none: a release build always carries the page"),
        Err(e) => panic!("cargo did not say the build's profile (PROFILE): {e}"),
    }
    "/// The build carries no page.\npub const PAGE: Option<&[(&str, &[u8])]> = None;\n".to_string()
}
