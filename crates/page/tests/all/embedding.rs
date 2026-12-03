//! What the build script of `page` decides, held without a build (`build_support/embed.rs`): what it tells cargo to
//! watch, what it builds in, and what it refuses. The verdicts come from the script's own words (a build without the
//! page fails and says how to make it, and so does one of a page not made from the sources at hand) and from cargo's
//! documentation of a script's lines: a path that `rerun-if-changed` names and that is not there runs the script again
//! at every build. That cargo does with the lines what its documentation says is held by builds of a small package
//! (`shared_target`), which run every night and before a merge that changes a build script.

use std::path::{Path, PathBuf};

use crate::embed;

/// The SHA-256 of `abc`, the one source of the page.
const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

/// A checkout of the workspace's layout whose page is built from its source and stamped, and the package's directory.
fn checkout() -> (tempfile::TempDir, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let manifest = root.path().join("crates/page");
    for (path, text) in [
        ("crates/page/Cargo.toml", "[package]\nname = \"page\"\n"),
        ("client/src/page.ts", "abc"),
        ("client/dist/index.html", "the page"),
        ("client/dist/assets/app.js", "the script"),
        ("client/dist/source.sha256", &format!("{ABC}  src/page.ts\n")),
    ] {
        let at = root.path().join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    (root, manifest)
}

/// The two lines the script says whatever becomes of the page.
const ALWAYS: [&str; 2] = [
    "cargo::rerun-if-env-changed=WF_CHECKOUT",
    "cargo::rerun-if-changed=../../client/dist",
];

#[test]
fn a_page_built_from_the_sources_at_hand_is_built_in_and_every_path_cargo_watches_is_there() {
    let (_root, manifest) = checkout();
    let embedding = embed::embedding(&manifest);
    assert_eq!(
        embedding.said,
        [ALWAYS[0], ALWAYS[1], "cargo::rerun-if-changed=../../client/src/page.ts"]
    );
    for line in &embedding.said {
        if let Some(path) = line.strip_prefix("cargo::rerun-if-changed=") {
            assert!(manifest.join(path).exists(), "{path} is watched and is not there");
        }
    }
    let code = embedding.code.unwrap();
    assert!(code.contains("(\"index.html\", include_bytes!("), "{code}");
    assert!(code.contains("(\"assets/app.js\", include_bytes!("), "{code}");
    assert!(!code.contains(embed::STAMP), "the stamp is built in: {code}");
}

/// What the script refuses the checkout with once `change` has been made to it.
fn refused(change: impl Fn(&Path)) -> String {
    let (root, manifest) = checkout();
    change(root.path());
    let embedding = embed::embedding(&manifest);
    assert_eq!(
        embedding.said, ALWAYS,
        "what cargo is told to watch as the page is refused"
    );
    let Err(why) = embedding.code else {
        panic!("the page is built in");
    };
    assert!(why.contains("npm run build"), "{why}");
    why
}

#[test]
fn a_page_without_its_entry_page_is_not_built_in() {
    let why = refused(|root| std::fs::remove_file(root.join("client/dist/index.html")).unwrap());
    assert!(why.contains("has no index.html"), "{why}");
}

#[test]
fn a_page_with_no_stamp_is_not_built_in() {
    let why = refused(|root| std::fs::remove_file(root.join("client/dist/source.sha256")).unwrap());
    assert!(why.contains("source.sha256"), "{why}");
}

#[test]
fn a_page_not_built_from_the_sources_at_hand_is_not_built_in() {
    let why = refused(|root| std::fs::write(root.join("client/src/page.ts"), "changed").unwrap());
    assert!(
        why.contains("src/page.ts is not as the page was built from it"),
        "{why}"
    );
}

#[test]
fn a_stamp_that_lists_no_file_is_not_built_in() {
    // Reference: the stamp is the proof that the page was made from the sources at hand (`build_support/stamp.rs`'s own
    // words); a stamp that names no source proves nothing of any, as a missing one does not. Both are refused alike.
    let why = refused(|root| std::fs::write(root.join("client/dist/source.sha256"), "").unwrap());
    assert!(why.contains("lists no file"), "{why}");
}
