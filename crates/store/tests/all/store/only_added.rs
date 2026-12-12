//! Records are only inserted. The current observation index is derived from those records. Only the named trigger
//! may change or take out its rows, using the statements listed here.

use std::fs;
use std::path::{Path, PathBuf};

/// The words of SQL that change or take out rows.
const CHANGING: [&str; 4] = ["update", "delete", "replace", "upsert"];

const SCHEMA: &str = "db/schema.sql";
const INDEX_MIGRATION: &str = "db/migrations/202612121500-index-the-observations-as-they-stand.sql";
const INDEX_TRIGGER: &str = "CREATE TRIGGER index_observation_change AFTER INSERT ON observation_changes\nBEGIN\n";
const INDEX_WRITES: [&str; 4] = [
    "UPDATE current_observations SET title_change = NEW.n WHERE observation = NEW.observation AND json_type(NEW.change, '$.Titled') = 'text';",
    "UPDATE current_observations SET taken_in_by = json_extract(NEW.change, '$.TakenIn') WHERE observation = NEW.observation AND json_type(NEW.change, '$.TakenIn') = 'integer';",
    r#"DELETE FROM current_observation_tags WHERE observation = NEW.observation AND (NEW.change = '"Deleted"' OR tag = json_extract(NEW.change, '$.Untagged'));"#,
    r#"DELETE FROM current_observations WHERE observation = NEW.observation AND NEW.change = '"Deleted"';"#,
];

/// The words of the text, lowercase: runs of letters, digits and underscores.
fn words(text: &str) -> Vec<String> {
    (text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')))
        .filter(|w| !w.is_empty())
        .map(str::to_ascii_lowercase)
        .collect()
}

/// Each file under `dir`, at any depth, into `files`: a subdirectory of the code holds code too, such as the crate's
/// `tests` directory, and none of it is passed over.
fn files_under(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the sources are listed") {
        let path = entry.expect("a source").path();
        if path.is_dir() {
            files_under(&path, files);
        } else {
            files.push(path);
        }
    }
}

/// `file` is relative to the repository root.
fn changing_words(file: &Path, text: &str) -> Vec<String> {
    let mut checked = text.to_string();
    if (file == Path::new(SCHEMA) || file == Path::new(INDEX_MIGRATION))
        && let Some((before, trigger)) = text.split_once(INDEX_TRIGGER)
        && let Some((body, after)) = trigger.split_once("\nEND;")
    {
        checked = format!("{before}\n");
        let mut remaining = INDEX_WRITES.to_vec();
        for statement in body.split_inclusive(';') {
            let sql = statement.split_whitespace().collect::<Vec<_>>().join(" ");
            if let Some(index) = remaining.iter().position(|allowed| *allowed == sql) {
                remaining.remove(index);
            } else {
                checked.push_str(statement);
            }
        }
        checked.push_str(after);
    }
    let words = words(&checked);
    let mut found: Vec<_> = words
        .iter()
        .filter(|word| CHANGING.contains(&word.as_str()))
        .cloned()
        .collect();
    if words.windows(2).any(|pair| pair == ["on", "conflict"]) {
        found.push("on conflict".to_string());
    }
    found
}

#[test]
fn neither_the_code_nor_the_schema_changes_or_takes_out_a_row() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the store is under crates");
    let mut files = vec![root.join(SCHEMA)];
    for dir in ["crates/store/src", "db/migrations"] {
        files_under(&root.join(dir), &mut files);
    }
    assert!(files.len() >= 4, "the sources were not found: {files:?}");
    for file in files {
        let text = fs::read_to_string(&file).expect("the source is read");
        let path = file
            .strip_prefix(root)
            .expect("the source is under the repository root");
        let found = changing_words(path, &text);
        assert_eq!(found, Vec::<String>::new(), "{} says {found:?}", path.display());
    }
}

#[test]
fn a_source_record_cannot_be_changed_in_the_observation_index_trigger() {
    let allowed = INDEX_WRITES.join("\n");
    for path in [SCHEMA, INDEX_MIGRATION] {
        let path = Path::new(path);
        let trigger = |body: &str| format!("{INDEX_TRIGGER}{body}\nEND;");
        assert!(changing_words(path, &trigger(&allowed)).is_empty());
        for mutation in [
            "UPDATE observations SET title = 'changed';",
            "DELETE FROM observation_tagged;",
            "REPLACE INTO observation_changes VALUES (1, 1, 1, '{}', 'changed');",
            "INSERT INTO observations (number) VALUES (1) ON\nCONFLICT DO NOTHING;",
        ] {
            let in_trigger = trigger(&format!("{allowed}\n{mutation}"));
            assert!(!changing_words(path, &in_trigger).is_empty(), "{mutation}");
        }
        assert!(!changing_words(path, &allowed).is_empty());
    }
    assert!(
        !changing_words(
            Path::new("crates/store/src/observations.rs"),
            &format!("{INDEX_TRIGGER}{allowed}\nEND;")
        )
        .is_empty()
    );
}

#[test]
fn only_the_observation_index_files_may_maintain_its_rows() {
    let trigger = format!("{INDEX_TRIGGER}{}\nEND;", INDEX_WRITES.join("\n"));
    for path in [SCHEMA, INDEX_MIGRATION] {
        assert!(changing_words(Path::new(path), &trigger).is_empty(), "{path}");
        let nested = format!("crates/store/src/{path}");
        assert_eq!(
            changing_words(Path::new(&nested), &trigger),
            ["update", "update", "delete", "delete"],
            "{nested} must be scanned like every other store source"
        );
    }
}
