//! The tables are only inserted into: neither the crate's code nor its schema says anything that would change or
//! take out a row. A migration changes no row: where it gives old rows a value, it makes the table anew and carries each
//! row across whole.

use std::fs;
use std::path::Path;

/// The words of SQL that change or take out rows.
const CHANGING: [&str; 4] = ["update", "delete", "replace", "upsert"];

/// The words of the text, lowercase: runs of letters, digits and underscores.
fn words(text: &str) -> Vec<String> {
    (text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Each file under `dir`, at any depth, into `files`: a subdirectory of the code holds code too, such as the crate's
/// `tests` directory, and none of it is passed over.
fn files_under(dir: &Path, files: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("the sources are listed") {
        let path = entry.expect("a source").path();
        if path.is_dir() {
            files_under(&path, files);
        } else {
            files.push(path.display().to_string());
        }
    }
}

#[test]
fn neither_the_code_nor_the_schema_changes_or_takes_out_a_row() {
    let root = env!("CARGO_MANIFEST_DIR");
    let mut files = vec![format!("{root}/../../db/schema.sql")];
    for dir in ["src", "../../db/migrations"] {
        files_under(Path::new(&format!("{root}/{dir}")), &mut files);
    }
    assert!(files.len() >= 4, "the sources were not found: {files:?}");
    for file in files {
        let text = fs::read_to_string(&file).expect("the source is read");
        let found: Vec<String> = (words(&text).into_iter())
            .filter(|w| CHANGING.contains(&w.as_str()))
            .collect();
        assert_eq!(found, Vec::<String>::new(), "{file} says {found:?}");
        // A conflict met by changing the row there is the same.
        assert!(
            !text.to_ascii_lowercase().contains("on conflict"),
            "{file} says on conflict"
        );
    }
}
