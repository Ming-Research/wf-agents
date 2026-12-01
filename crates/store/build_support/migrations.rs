//! Reading the directory of the migrations (`db/migrations/`) for the build script, and the Rust text that builds its
//! files into the program. The script and the tests of the crate share it through `#[path]`, so that what the build
//! refuses is held to what it should refuse.
//!
//! The migrations are done in the byte order of their names, so a name must be what that order is meant to follow: the
//! minute the migration was written, as twelve digits, a hyphen, and lower-case words joined by hyphens, ending in
//! `.sql`. A directory in the directory, a file of another kind and a name of another shape are refused, so that
//! the order never rests on a file the build did not mean to take.

use std::path::{Path, PathBuf};

/// Whether `name` is the name of a migration: twelve digits, a hyphen, one or more of the characters `a` to `z`, `0` to
/// `9` and `-`, and `.sql`.
pub fn is_a_migrations_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".sql") else {
        return false;
    };
    let Some((minute, words)) = stem.split_once('-') else {
        return false;
    };
    minute.len() == 12
        && minute.bytes().all(|b| b.is_ascii_digit())
        && !words.is_empty()
        && words
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// The migrations in `dir`, each by its name and where it is, in the byte order of the names; or why the directory is
/// not a directory of migrations. A name that begins with a dot is a tool's own, such as the `.DS_Store` the Finder
/// leaves, and is not one.
pub fn list(dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let entries = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            return Err(format!(
                "{}: a directory in the directory of the migrations",
                path.display()
            ));
        }
        if !is_a_migrations_name(&name) {
            return Err(format!(
                "{}: not named as a migration is, by twelve digits for the minute it was written, a hyphen, lower-case words \
                 joined by hyphens and `.sql`",
                path.display()
            ));
        }
        found.push((name, path));
    }
    found.sort();
    Ok(found)
}

/// The text of `pub static MIGRATION_FILES`, each migration's name and its SQL, which the program holds; the SQL is
/// read from where each file is, by its full path.
pub fn generate(files: &[(String, PathBuf)]) -> Result<String, String> {
    let mut text = String::from("pub static MIGRATION_FILES: &[(&str, &str)] = &[\n");
    for (name, path) in files {
        let full = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
        text.push_str(&format!(
            "    ({name:?}, include_str!({:?})),\n",
            full.display().to_string()
        ));
    }
    text.push_str("];\n");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn directory_with(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            std::fs::write(dir.path().join(file), "SELECT 1;").unwrap();
        }
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        list(dir).unwrap().into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn the_migrations_come_by_their_names_in_byte_order_without_the_tools_own() {
        let dir = directory_with(&[
            "202611301400-b.sql",
            "202611281200-z.sql",
            "202611301400-a.sql",
            "202611301400-a-b.sql",
            ".DS_Store",
        ]);
        assert_eq!(
            names(dir.path()),
            [
                "202611281200-z.sql",
                "202611301400-a-b.sql",
                "202611301400-a.sql",
                "202611301400-b.sql"
            ]
        );
    }

    #[test]
    fn a_directory_in_the_directory_is_refused() {
        let dir = directory_with(&["202611281200-z.sql"]);
        std::fs::create_dir(dir.path().join("202611281300-a-directory.sql")).unwrap();
        let error = list(dir.path()).unwrap_err();
        assert!(error.contains("a directory"), "{error}");
    }

    #[test]
    fn a_file_that_is_not_sql_is_refused() {
        let dir = directory_with(&["202611281200-z.sql", "202611281300-notes.txt"]);
        let error = list(dir.path()).unwrap_err();
        assert!(error.contains("202611281300-notes.txt"), "{error}");
    }

    #[test]
    fn a_name_of_another_shape_is_refused() {
        for bad in [
            "20261128120-short-minute.sql",
            "2026112812000-long-minute.sql",
            "202611281200.sql",
            "202611281200-.sql",
            "202611281200-Upper.sql",
            "202611281200-under_score.sql",
            "202611281200-with space.sql",
            "20261128120a-letter-in-minute.sql",
            "words-only.sql",
        ] {
            let dir = directory_with(&["202611281200-z.sql", bad]);
            let error = list(dir.path()).unwrap_err();
            assert!(error.contains(bad), "{bad}: {error}");
        }
    }

    #[test]
    fn a_directory_that_cannot_be_read_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let error = list(&dir.path().join("none")).unwrap_err();
        assert!(error.contains("none"), "{error}");
    }

    #[test]
    fn the_text_built_holds_each_migration_by_its_name_and_where_it_is() {
        let dir = directory_with(&["202611281200-z.sql", "202611281100-a.sql"]);
        let text = generate(&list(dir.path()).unwrap()).unwrap();
        let first = text.find("202611281100-a.sql").expect("the first is named");
        let second = text.find("202611281200-z.sql").expect("the second is named");
        assert!(first < second, "{text}");
        let full = dir.path().join("202611281100-a.sql").canonicalize().unwrap();
        assert!(
            text.contains(&format!("include_str!({:?})", full.display().to_string())),
            "{text}"
        );
        assert!(
            text.starts_with("pub static MIGRATION_FILES: &[(&str, &str)] = &["),
            "{text}"
        );
    }
}
