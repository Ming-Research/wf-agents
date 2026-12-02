//! The build script of `wf-agents`, which builds the repository's `flow/` into the program and says which commit the
//! program was built from. What the script decides, the lines it tells cargo and the directory it reads, is held
//! without a build (`build_support/flows.rs`); how the files of a directory become the program's is held by the tests
//! of `tree.rs` in the crate `page`. The reference of each verdict is what cargo's documentation says of the values a
//! script is given and the paths it watches, and what the script's own comment says it does: the build gives the commit
//! named in `WF_BUILD_COMMIT`, `unknown` where none, and the files of its own checkout's `flow/`.
//!
//! One test builds a small package of the workspace's layout (`crates/page/build_support`, `crates/wf-agents` with the
//! real `build.rs`, `flow/` beside them) with cargo, with a build directory of its own, and asks the program it made
//! what it says: that cargo runs the script again where the value of a variable it watches comes or goes, and not where
//! it stays. A build takes cargo and rustc about a tenth of a second, so the test runs every night and before a merge
//! that changes a build script (`.config/nightly.toml`); the builds of the crate `page` hold the rest of what cargo
//! does with the lines both scripts say.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::flows;

/// The build script under test, and the files it includes.
const BUILD: &str = include_str!("../../build.rs");
const COMMIT_RS: &str = include_str!("../../build_support/commit.rs");
const FLOWS_RS: &str = include_str!("../../build_support/flows.rs");
const TREE_RS: &str = include_str!("../../../page/build_support/tree.rs");
/// The configuration that gives each checkout's build the path of the checkout, which the script watches.
const CARGO_CONFIG: &str = include_str!("../../../../.cargo/config.toml");

/// One checkout of the layout, written whole. `flows` are the files of its `flow/`, each by its path and text.
fn checkout(base: &Path, name: &str, flows: &[(&str, &str)]) -> PathBuf {
    let root = base.join(name);
    let package = root.join("crates/wf-agents");
    for dir in [
        package.join("src"),
        package.join("build_support"),
        root.join("crates/page/build_support"),
        root.join(".cargo"),
        root.join("flow"),
    ] {
        std::fs::create_dir_all(dir).unwrap();
    }
    let put = |path: PathBuf, text: &str| std::fs::write(path, text).unwrap();
    put(root.join(".cargo/config.toml"), CARGO_CONFIG);
    put(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"crates/wf-agents\"]\nresolver = \"3\"\n",
    );
    put(
        package.join("Cargo.toml"),
        "[package]\nname = \"tiny\"\nversion = \"0.1.0\"\nedition = \"2024\"\npublish = false\n",
    );
    put(package.join("build.rs"), BUILD);
    put(package.join("build_support/commit.rs"), COMMIT_RS);
    put(package.join("build_support/flows.rs"), FLOWS_RS);
    put(root.join("crates/page/build_support/tree.rs"), TREE_RS);
    put(
        package.join("src/main.rs"),
        "include!(concat!(env!(\"OUT_DIR\"), \"/flows.rs\"));\n\
         fn main() {\n    \
         let wanted = std::env::args().nth(1).unwrap_or_default();\n    \
         match wanted.as_str() {\n        \
         \"commit\" => print!(\"{}\", env!(\"WF_COMMIT\")),\n        \
         \"names\" => print!(\"{}\", FLOWS.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(\",\")),\n        \
         file => {\n            for (name, bytes) in FLOWS {\n                \
         if *name == file {\n                    print!(\"{}\", String::from_utf8_lossy(bytes));\n                }\n            }\n        }\n    }\n}\n",
    );
    for (path, text) in flows {
        let place = root.join("flow").join(path);
        std::fs::create_dir_all(place.parent().unwrap()).unwrap();
        std::fs::write(place, text).unwrap();
    }
    root
}

/// A build of the checkout in the build directory `target`, with `commit` as `WF_BUILD_COMMIT` or without it.
fn cargo_build(checkout: &Path, target: &Path, commit: Option<&str>) -> Output {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = Command::new(cargo);
    command
        .args(["build", "-v", "--color", "never"])
        .current_dir(checkout)
        .env("CARGO_TARGET_DIR", target)
        // The repository's configuration gives the checkout's path to its builds as `WF_CHECKOUT`, and the program that
        // runs the tests is given it as the repository's own, which cargo does not replace in a build it runs from
        // there. Taken away, each checkout's build gets its own value from its own configuration.
        .env_remove("WF_CHECKOUT");
    match commit {
        Some(commit) => command.env("WF_BUILD_COMMIT", commit),
        None => command.env_remove("WF_BUILD_COMMIT"),
    };
    command.output().expect("cargo runs")
}

/// Builds, and gives what cargo said.
fn built(checkout: &Path, target: &Path, commit: Option<&str>) -> String {
    let out = cargo_build(checkout, target, commit);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "the build of {} failed: {said}",
        checkout.display()
    );
    said
}

/// What the program built last says to this question.
fn asked(target: &Path, question: &str) -> String {
    let out = Command::new(target.join("debug/tiny"))
        .arg(question)
        .output()
        .expect("the program runs");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn the_commit_a_build_is_given_is_the_commit_the_program_says_and_a_build_without_one_says_unknown() {
    let base = tempfile::tempdir().unwrap();
    let target = base.path().join("target");
    let a = checkout(base.path(), "a", &[("alpha/flow.toml", "alpha")]);
    built(&a, &target, None);
    assert_eq!(asked(&target, "commit"), "unknown");
    // The commit given is said, though nothing in the checkout changed: the value is what the script watches.
    built(&a, &target, Some("0123abc"));
    assert_eq!(asked(&target, "commit"), "0123abc");
    // The first line only, trimmed.
    built(&a, &target, Some("  fedcba9-dirty  \nanything else"));
    assert_eq!(asked(&target, "commit"), "fedcba9-dirty");
    // And a build given none after one that was given says unknown, not the earlier one.
    built(&a, &target, None);
    assert_eq!(asked(&target, "commit"), "unknown");
    // The same value again compiles nothing.
    built(&a, &target, Some("0123abc"));
    let again = built(&a, &target, Some("0123abc"));
    assert!(
        !again.contains("Compiling"),
        "a build with the same commit compiled: {again}"
    );
}

#[test]
fn the_script_watches_its_own_checkouts_path_its_flows_and_the_commit_given_and_gives_the_commit() {
    let base = tempfile::tempdir().unwrap();
    let a = checkout(base.path(), "a", &[("alpha/flow.toml", "alpha")]);
    let manifest = a.join("crates/wf-agents");
    let carrying = flows::carrying(&manifest, "0123abc");
    assert_eq!(
        carrying.said,
        [
            "cargo::rerun-if-env-changed=WF_CHECKOUT",
            "cargo::rerun-if-changed=../../flow",
            "cargo::rerun-if-env-changed=WF_BUILD_COMMIT",
            "cargo::rustc-env=WF_COMMIT=0123abc",
        ]
    );
    // A path cargo watches that is not there runs the script again at every build (cargo's documentation).
    for line in &carrying.said {
        if let Some(path) = line.strip_prefix("cargo::rerun-if-changed=") {
            assert!(manifest.join(path).is_dir(), "{path} is watched and is not there");
        }
    }
    assert_eq!(
        carrying.flows.canonicalize().unwrap(),
        a.join("flow").canonicalize().unwrap()
    );
}
