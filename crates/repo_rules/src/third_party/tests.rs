use super::*;
use crate::root;

#[test]
fn every_build_asks_for_the_same_features_of_each_third_party_crate() {
    let found = findings_of(&root());
    assert!(
        found.is_empty(),
        "every crate of the workspace is to have {THIRD_PARTY} in its [dev-dependencies], and not in its \
         [dependencies]; {THIRD_PARTY} names every third-party crate with all the features the crates ask for, and \
         each crate takes a third-party crate's version from the root's [workspace.dependencies] \
         (`name.workspace = true`). Otherwise a build of one crate's tests asks for other features than a build of \
         the whole workspace and compiles the third-party crates and every crate above them again (principle 3 of \
         docs/fast-checks.md). Name each crate and feature below in crates/third-party/Cargo.toml, or take out of it \
         what no crate asks for:\n{}",
        found.join("\n")
    );
}

/// What the guard finds in the root's manifest and the crates' manifests given, each as its path and its text.
fn found_in(workspace: &str, crates: &[(&str, &str)]) -> Vec<String> {
    let workspace: toml::Table = toml::from_str(workspace).unwrap_or_else(|e| panic!("{e}"));
    let members: Vec<Manifest> = crates.iter().map(|(at, text)| manifest(at, text)).collect();
    findings(&workspace, &members)
}

const WORKSPACE: &str = r#"
[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
tokio = "1"
axum = { version = "0.8", default-features = false }
"#;

const THIRD: &str = r#"
[package]
name = "third-party"
[dependencies]
serde.workspace = true
tokio = { workspace = true, features = ["rt", "time"] }
axum.workspace = true
"#;

#[test]
fn crates_that_ask_for_what_the_list_names_and_depend_on_it_are_not_found() {
    let a = r#"
[package]
name = "a"
[dependencies]
b = { path = "../b" }
serde.workspace = true
tokio = { workspace = true, features = ["rt"] }
[dev-dependencies]
third-party = { path = "../third-party" }
tokio = { workspace = true, features = ["time"] }
"#;
    let b = r#"
[package]
name = "b"
[dependencies]
axum.workspace = true
[dev-dependencies]
third-party = { path = "../third-party" }
[target.'cfg(unix)'.dependencies]
serde = { workspace = true, features = ["derive"] }
"#;
    assert_eq!(
        found_in(
            WORKSPACE,
            &[("t/Cargo.toml", THIRD), ("a/Cargo.toml", a), ("b/Cargo.toml", b)]
        ),
        Vec::<String>::new()
    );
}

#[test]
fn a_crate_or_feature_the_list_does_not_name_and_a_crate_that_takes_the_list_wrongly_are_found() {
    let a = r#"
[package]
name = "a"
[dependencies]
serde = { workspace = true, features = ["rc"] }
tokio = { workspace = true, features = ["rt", "time"] }
[dev-dependencies]
tempfile = "3"
[build-dependencies]
cc = { workspace = true }
[target.'cfg(unix)'.dependencies]
axum = { workspace = true, default-features = true }
"#;
    let b = r#"
[package]
name = "b"
[dependencies]
third-party = { path = "../third-party" }
[dev-dependencies]
third-party = { path = "../third-party" }
"#;
    assert_eq!(
        found_in(
            WORKSPACE,
            &[("t/Cargo.toml", THIRD), ("a/Cargo.toml", a), ("b/Cargo.toml", b)]
        ),
        [
            "a/Cargo.toml: third-party is not in its [dev-dependencies]",
            "a/Cargo.toml [dependencies] serde: third-party does not name its feature rc",
            "a/Cargo.toml [dev-dependencies] tempfile: the version is not taken from the root",
            "a/Cargo.toml [dev-dependencies] tempfile: third-party does not name it",
            "a/Cargo.toml [build-dependencies] cc: the root names no version of it",
            "a/Cargo.toml [build-dependencies] cc: third-party does not name it",
            "a/Cargo.toml [target.cfg(unix).dependencies] axum: the default features are not taken from the root",
            "b/Cargo.toml: third-party is in its [dependencies], which brings into the binary what only the tests ask \
             for",
        ]
    );
}

#[test]
fn what_the_list_names_and_no_crate_asks_for_is_found() {
    let a = r#"
[package]
name = "a"
[dependencies]
serde.workspace = true
tokio = { workspace = true, features = ["rt"] }
[dev-dependencies]
third-party = { path = "../third-party" }
"#;
    assert_eq!(
        found_in(WORKSPACE, &[("t/Cargo.toml", THIRD), ("a/Cargo.toml", a)]),
        [
            "t/Cargo.toml: axum is asked for by no crate",
            "t/Cargo.toml: the feature time of tokio is asked for by no crate",
        ]
    );
}
