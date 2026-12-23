//! Tests of the guard of file names, on the repository and on made-up lists of files.

use super::*;

#[test]
fn no_two_names_of_the_repository_differ_only_in_case() {
    let found = findings(&crate::root());
    assert!(found.is_empty(), "{}", found.join("\n"));
}

fn of(paths: &[&str]) -> Vec<String> {
    clashes(&paths.iter().map(|p| p.to_string()).collect::<Vec<_>>())
}

#[test]
fn two_files_or_two_directories_of_one_directory_that_differ_only_in_case_are_said() {
    assert_eq!(
        of(&["a/Note.md", "a/note.md"]),
        ["a/: Note.md and note.md differ only in case"]
    );
    assert_eq!(of(&["a/b/x", "a/B/y"]), ["a/: B and b differ only in case"]);
    assert_eq!(of(&["Docs", "docs/x"]), [": Docs and docs differ only in case"]);
}

// The two files that turned a build of the page red on macOS, which is not told by their whole names.
#[test]
fn two_module_files_whose_names_without_extensions_differ_only_in_case_are_said() {
    assert_eq!(
        of(&["client/src/Changes.tsx", "client/src/changes.ts"]),
        [
            "client/src/: Changes.tsx and changes.ts differ only in case without their extensions, which an import leaves out"
        ]
    );
}

#[test]
fn names_that_do_not_clash_are_not_said() {
    assert_eq!(
        of(&[
            "a/index.ts",
            "a/index.tsx",
            "a/Changes.test.ts",
            "a/changes.ts",
            "a/Readme.md",
            "a/readme.txt",
            "b/Note.md",
            "c/note.md",
        ]),
        Vec::<String>::new()
    );
}
