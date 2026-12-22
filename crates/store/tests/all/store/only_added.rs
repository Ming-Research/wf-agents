//! Records are only inserted. The observation index and current account readings are maintained by the listed
//! statements in their own sources.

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
const CEILING_SOURCE: &str = "crates/store/src/account_ceilings.rs";
const CEILING_WRITES: [&str; 6] = [
    r#"r"INSERT INTO account_usage_ceilings (account, window, edit, reading) VALUES (?1, ?2, ?3, ?4)
ON CONFLICT (account, window) DO UPDATE SET edit = excluded.edit, reading = excluded.reading""#,
    r#"r"UPDATE account_usage_ceilings SET reading = ?3 WHERE account = ?1 AND window = ?2""#,
    r#"r"DELETE FROM account_usage_ceilings WHERE account = ?1 AND window = ?2""#,
    r#"r"DELETE FROM account_usage_ceilings WHERE account = ?1""#,
    r#"r"INSERT INTO account_retained_provider_limits (account, limits) VALUES (?1, ?2)
ON CONFLICT (account) DO UPDATE SET limits = excluded.limits""#,
    r#"r"DELETE FROM account_retained_provider_limits WHERE account = ?1""#,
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
    if file == Path::new(CEILING_SOURCE) {
        for sql in CEILING_WRITES {
            checked = checked.replacen(sql, "", 1);
        }
    }
    let words = words(&checked);
    let mut found: Vec<_> = words
        .iter()
        .filter(|word| CHANGING.contains(&word.as_str()))
        .cloned()
        .collect();
    // `ON CONFLICT DO NOTHING` adds the row or leaves the table as it is; every other use of the words is found.
    let conflicts = words
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| *pair == ["on", "conflict"]);
    let mut after = conflicts.map(|(at, _)| words.get(at + 2..at + 4));
    if after.any(|next| next.is_none_or(|next| next != ["do", "nothing"])) {
        found.push("on conflict".to_string());
    }
    found
}

#[test]
fn only_the_named_usage_cache_statements_may_change_its_rows() {
    let file = Path::new(CEILING_SOURCE);
    let allowed = CEILING_WRITES.join("\n");
    assert!(changing_words(file, &allowed).is_empty());
    assert!(!changing_words(Path::new("crates/store/src/lib.rs"), &allowed).is_empty());
    let statements = [
        allowed.replace("account_usage_ceilings", "account_usage_ceiling_edits"),
        allowed.replace("account_retained_provider_limits", "account_usage_ceiling_edits"),
        format!("{allowed}\nUPDATE accounts SET left_ceiling = NULL;"),
        format!("{allowed}\n{}", CEILING_WRITES[1]),
        format!("{allowed}\nDELETE FROM account_retained_provider_limits;"),
        format!("{allowed}\nUPDATE account_retained_provider_limits SET limits = '[]' WHERE account = ?1;"),
        format!("{allowed}\n{}", CEILING_WRITES[5]),
    ];
    for text in statements {
        assert!(!changing_words(file, &text).is_empty(), "{text}");
    }
}

#[test]
fn a_conflict_clause_passes_only_where_it_does_nothing() {
    let file = Path::new("crates/store/src/lib.rs");
    assert!(changing_words(file, "INSERT INTO t (a) VALUES (1) ON\nCONFLICT DO NOTHING").is_empty());
    for text in [
        "a INTEGER UNIQUE ON CONFLICT IGNORE",
        "ON CONFLICT DO NOTHING; ON CONFLICT",
    ] {
        assert_eq!(changing_words(file, text), ["on conflict"], "{text}");
    }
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
            "INSERT INTO observations (number) VALUES (1) ON\nCONFLICT DO UPDATE SET number = 2;",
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
