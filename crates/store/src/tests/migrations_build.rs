// The build script's migrations code, which the tests of the crate hold to what it should do. It is not part of the
// crate: the build script compiles the same file, `build_support/migrations.rs`.
include!("../../build_support/migrations.rs");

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
