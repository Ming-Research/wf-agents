// Reading the directory of the migrations (`db/migrations/`) for the build script, and the Rust text that builds its
// files into the program. The script compiles it, and the tests of the crate read it with `include!`, so that what the
// build refuses is held to what it should refuse.
//
// The migrations are done in the byte order of their names, so a name must be what that order is meant to follow: the
// minute the migration was written, as twelve digits, a hyphen, and lower-case words joined by hyphens, ending in
// `.sql`. A directory in the directory, a file of another kind and a name of another shape are refused, so that
// the order never rests on a file the build did not mean to take.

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
