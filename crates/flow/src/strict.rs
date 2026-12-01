//! The one reader of the TOML files the engine reads into a shape: the installation's settings, a project's declaration,
//! the flow's own files and a script. It names every key a file has that its shape does not, each with its path in the
//! file, instead of stopping at the first, and it hands over what it could read beside them, so that the faults of the
//! values can be said in the same pass (principle report-all-at-once). No shape refuses an unknown key itself: reading
//! a file into one by any other way would take the key in silently, which the test of this crate that scans the code
//! for such reads holds against (principle nothing-passes-for-normal).

use serde::Deserialize;
use serde::de::DeserializeOwned;

/// A key of a file that its shape does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unknown {
    /// Where it is in the file, as its keys joined by `.`, an element of an array by its number.
    pub path: String,
    /// The key itself, the last of its path.
    pub key: String,
}

impl Unknown {
    fn of(path: &serde_ignored::Path<'_>) -> Unknown {
        let key = match path {
            serde_ignored::Path::Map { key, .. } => key.clone(),
            serde_ignored::Path::Seq { index, .. } => index.to_string(),
            other => other.to_string(),
        };
        Unknown {
            path: path.to_string(),
            key,
        }
    }

    /// What is said of the key, the same as the words of a shape that refuses an unknown key.
    pub fn said(&self) -> String {
        format!("unknown field `{}`", self.key)
    }
}

/// What reading a file into a shape gave: the value where the file fits the shape, every unknown key it has, and why it
/// does not fit where it does not. A file with an unknown key and nothing else wrong has a value as well.
#[derive(Debug)]
pub struct Strict<T> {
    /// The shape read from the file; none where the file is no TOML or does not fit the shape.
    pub value: Option<T>,
    /// Each key the file has that the shape does not, in the order the reader met them.
    pub unknown: Vec<Unknown>,
    /// Why the file is no TOML or does not fit the shape, where it does not.
    pub error: Option<String>,
}

impl<T> Strict<T> {
    /// Each fault of the file, said with where the file was read, which is not said where `at` is empty: each unknown
    /// key with its path, then the error.
    pub fn lines(&self, at: &str) -> Vec<String> {
        let with = |text: String| if at.is_empty() { text } else { format!("{at}: {text}") };
        let unknown = (self.unknown.iter()).map(|unknown| with(format!("{}: {}", unknown.path, unknown.said())));
        let error = self.error.iter().map(|error| with(error.clone()));
        unknown.chain(error).collect()
    }

    /// The value where the file is wholly right, else every fault of it, said with where it was read and joined by
    /// `; `.
    pub fn whole(self, at: &str) -> Result<T, String> {
        let lines = self.lines(at);
        match self.value {
            Some(value) if lines.is_empty() => Ok(value),
            _ => Err(lines.join("; ")),
        }
    }
}

/// The text of a TOML file, read into its shape.
pub fn text<T: DeserializeOwned>(text: &str) -> Strict<T> {
    match toml::de::Deserializer::parse(text) {
        Ok(deserializer) => read(deserializer),
        Err(e) => Strict {
            value: None,
            unknown: Vec::new(),
            error: Some(words(&e)),
        },
    }
}

/// A table of a TOML file already read, read into its shape: the same paths and keys as its text gives.
pub fn table<T: DeserializeOwned>(table: toml::Table) -> Strict<T> {
    read(table)
}

fn read<'de, T, D>(deserializer: D) -> Strict<T>
where
    T: Deserialize<'de>,
    D: serde::Deserializer<'de, Error = toml::de::Error>,
{
    let mut unknown = Vec::new();
    let result = serde_ignored::deserialize(deserializer, |path| unknown.push(Unknown::of(&path)));
    match result {
        Ok(value) => Strict {
            value: Some(value),
            unknown,
            error: None,
        },
        Err(e) => Strict {
            value: None,
            unknown,
            error: Some(words(&e)),
        },
    }
}

fn words(error: &toml::de::Error) -> String {
    error.to_string().trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Outer {
        name: String,
        #[serde(default)]
        inner: Inner,
        #[serde(default)]
        list: Vec<Inner>,
    }

    #[derive(Debug, Default, Deserialize, PartialEq)]
    struct Inner {
        #[serde(default)]
        size: u32,
    }

    fn said(read: &Strict<Outer>) -> Vec<String> {
        read.lines("file")
    }

    #[test]
    fn every_unknown_key_is_named_with_its_path_and_the_value_is_still_read() {
        let read =
            text::<Outer>("name = \"a\"\nextra = 1\n[inner]\nsize = 2\nmore = 3\n[[list]]\nsize = 4\nlast = 5\n");
        assert_eq!(
            said(&read),
            [
                "file: extra: unknown field `extra`",
                "file: inner.more: unknown field `more`",
                "file: list.0.last: unknown field `last`",
            ]
        );
        let value = read.value.expect("the value is read beside the unknown keys");
        assert_eq!(value.inner, Inner { size: 2 });
        assert_eq!(value.list, [Inner { size: 4 }]);
    }

    #[test]
    fn an_unknown_key_is_said_before_the_error_that_comes_after_it() {
        let read = text::<Outer>("name = \"a\"\nextra = 1\n[inner]\nsize = \"big\"\n");
        let lines = said(&read);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert_eq!(lines[0], "file: extra: unknown field `extra`");
        assert!(lines[1].starts_with("file: ") && lines[1].contains("size"), "{lines:?}");
        assert!(read.value.is_none());
    }

    #[test]
    fn a_file_that_is_no_toml_has_an_error_alone() {
        let read = text::<Outer>("name = = 1");
        assert!(read.unknown.is_empty() && read.value.is_none());
        assert_eq!(said(&read).len(), 1);
    }

    #[test]
    fn a_table_gives_the_same_paths_as_its_text() {
        let source = "name = \"a\"\nextra = 1\n[inner]\nsize = 2\nmore = 3\n";
        let by_text = text::<Outer>(source);
        let by_table = table::<Outer>(toml::from_str(source).expect("the table reads"));
        assert_eq!(by_text.unknown, by_table.unknown);
        assert_eq!(by_text.value, by_table.value);
    }

    #[test]
    fn a_file_wholly_right_is_the_value_and_any_other_is_every_fault_joined() {
        assert_eq!(
            text::<Outer>("name = \"a\"").whole("file").expect("it is right").name,
            "a"
        );
        let refused = text::<Outer>("name = \"a\"\nx = 1\ny = 2").whole("file").unwrap_err();
        assert_eq!(refused, "file: x: unknown field `x`; file: y: unknown field `y`");
    }
}
