//! The work's own change under a set of paths of the project, told file by file: what the check of the paths the project
//! protects ([`crate::protected`]) and the one of its expected values ([`crate::expected`]) both read.
//!
//! The work's own change is what its branch's head holds under those paths that main, where the branch left it, does
//! not: each file it adds, changes or deletes; a file moved is one deleted and one added. A file's change is told by its
//! path and the lines it removes and adds, in order, with neither the lines around them nor where they stand, so that
//! main changing the same file elsewhere is no other change and a change of any of those lines is another change. While
//! main's file is as it was, it is told by the content the file ends with as well, so that the same lines put elsewhere
//! in the file are another change; once main's file is another, that content is main's too, and the lines alone tell the
//! change ([`Told::is`]). That is how a reason of expected values holds. The protected paths ask where a change stands
//! too, and so keep, in [`File::carried`], which earlier tellings are this change on main's file as it now is
//! ([`crate::protected`]).
//!
//! Git is run with no program the repository's configuration or attributes could name, and so that neither can keep a
//! file's content out of the change shown and told: each diff compares two commits and is given as text, with no
//! external diff, no conversion and no colour, so that it runs no program and needs no look at the configuration first. A
//! change is told by the bytes git gives, never by a text made of them, which may be the same of two. Each path git
//! gives is taken as it is, never as a pattern.

use serde::{Deserialize, Serialize};

use crate::git::{self, Place};
use crate::programs::Git;

/// The options every diff of the look is given, so that it says the same whatever the repository's configuration and
/// attributes say: no program the configuration names, no conversion an attribute names, every file shown as text, no
/// colour, and a submodule shown by its commit and never left out.
const SAFE_DIFF: [&str; 7] = [
    "--no-ext-diff",
    "--no-textconv",
    "--text",
    "--no-renames",
    "--no-color",
    "--submodule=short",
    "--ignore-submodules=none",
];

/// How the lines begin that say, above the lines of a file's diff, that the file is added, deleted or of another mode.
const MODES: [&str; 4] = ["new file mode ", "deleted file mode ", "old mode ", "new mode "];

/// What tells a file's change from any other, beside its path.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Told {
    /// The content main's file has where the work's branch left main, and the content the file ends with, as git names
    /// them.
    pub(crate) from: String,
    pub(crate) to: String,
    /// The digest of the lines it removes and adds ([`told`]).
    pub(crate) lines: String,
}

/// Two tellings are equal where they tell the same contents and lines.
impl PartialEq for Told {
    fn eq(&self, other: &Told) -> bool {
        self.from == other.from && self.to == other.to && self.lines == other.lines
    }
}

impl Eq for Told {}

impl Told {
    /// Whether the two are one change: the same lines, and, where main's file is the same, the same content at the end.
    pub(crate) fn is(&self, other: &Told) -> bool {
        self.lines == other.lines && (self.from != other.from || self.to == other.to)
    }
}

/// The lines of a file's diff that tell its change, as git writes them, in their order: each line it removes or adds,
/// with its sign and, where the file ends after it with no line break, git's line that says so; and each line that says
/// the file is added, deleted or of another mode. No line around them, and nothing that says where they stand, is one.
fn told(diff: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    // Whether the line stands under a hunk's header, where its first character says what it is, and whether the line
    // before it was removed or added.
    let (mut hunk, mut signed) = (false, false);
    for line in diff.split(|byte| *byte == b'\n') {
        match line.first() {
            Some(b'@') => hunk = true,
            Some(b'+' | b'-') if hunk => {
                lines.push(line);
                signed = true;
            }
            Some(b'\\') if hunk => lines.extend(signed.then_some(line)),
            Some(b' ') | None if hunk => signed = false,
            // The lines above a file's hunks: of a file that becomes a link, git gives them again for the second.
            _ => {
                hunk = false;
                if MODES.iter().any(|mode| line.starts_with(mode.as_bytes())) {
                    lines.push(line);
                }
            }
        }
    }
    lines
}

/// A file of the work's own change under the paths a look is given.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) path: String,
    /// Its change, told from any other.
    pub(crate) told: Told,
    /// Its change, as text.
    pub(crate) diff: String,
    /// The earlier tellings of the file that are this change on main's file as it is now, filled by the look that
    /// compares them ([`crate::protected::carry`]).
    pub(crate) carried: Vec<Told>,
    /// What its change waits for, filled by the look that weighs it ([`crate::sent_texts`]).
    pub(crate) waits: Waits,
}

/// What the change of a protected file waits for before it merges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Waits {
    /// The answer to the engine's question, as every protected file does.
    #[default]
    Answer,
    /// The work's review alone, which judges it with why it is made.
    Review,
    /// The owner's own answer, for this reason.
    Owner(String),
}

impl File {
    /// Whether the change deletes the file: git names the content it ends with by zeros.
    pub(crate) fn deleted(&self) -> bool {
        self.told.to.bytes().all(|byte| byte == b'0')
    }

    /// The file of this path, whose content, as git names it, was `from` and is `to`, by git's diff of it; or why its
    /// change cannot be told.
    pub(crate) fn of(path: &str, (from, to): (&str, &str), diff: &[u8]) -> Result<File, String> {
        let lines = told(diff);
        if lines.is_empty() {
            return Err(format!("git shows nothing of the change of {path}"));
        }
        Ok(File {
            path: path.to_string(),
            told: Told {
                from: from.to_string(),
                to: to.to_string(),
                lines: work::digest_bytes(&lines.join(&b'\n')),
            },
            diff: String::from_utf8_lossy(diff).trim_end().to_string(),
            carried: Vec::new(),
            waits: Waits::default(),
        })
    }

    /// Whether the change leaves the file a plain one: it changes no mode, and adds no link and nothing that runs.
    pub(crate) fn regular(&self) -> bool {
        (self.diff.lines())
            .take_while(|line| !line.starts_with("@@"))
            .all(|line| {
                !line.starts_with("old mode ")
                    && (line.strip_prefix("new file mode ")).is_none_or(|mode| mode == "100644")
            })
    }

    /// How many words the lines its change adds and removes hold, as (added, removed), counted from its diff.
    pub(crate) fn words(&self) -> (usize, usize) {
        word_counts(self.diff.as_bytes())
    }
}

/// How many words the lines of a diff that tell its change add and remove, as (added, removed).
fn word_counts(diff: &[u8]) -> (usize, usize) {
    let lines = told(diff);
    let words = |sign: u8| -> usize {
        (lines.iter())
            .filter_map(|line| line.strip_prefix(&[sign]))
            .map(|line| service::word_count(&String::from_utf8_lossy(line)))
            .sum()
    };
    (words(b'+'), words(b'-'))
}

/// The work's own change under the paths a look is given, between where it left main and its head.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// Each file it touches, in the order git gives them.
    pub(crate) files: Vec<File>,
}

/// The change under the paths between `base` and `head`, as the work's worktree holds the repository; empty where it
/// is given no path. Both diffs compare two commits, with no external diff and no conversion ([`SAFE_DIFF`]),
/// so that no program the repository's configuration names can run, and no look at the configuration is needed first.
pub(crate) async fn change(place: &Place, base: &str, head: &str, paths: &[String]) -> Result<Change, String> {
    let mut files = Vec::new();
    for ((from, to), path) in raw(place, base, head, paths).await? {
        files.push(file(place, base, head, &path, (&from, &to)).await?);
    }
    Ok(Change { files })
}

/// The files under the paths that differ between `base` and `head`, each with the blobs it had and has; none where it
/// is given no path.
pub(crate) async fn raw(
    place: &Place,
    base: &str,
    head: &str,
    paths: &[String],
) -> Result<Vec<((String, String), String)>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<&str> = vec!["diff"];
    args.extend(SAFE_DIFF);
    args.extend(["--raw", "-z", "--no-abbrev", base, head, "--"]);
    args.extend(paths.iter().map(String::as_str));
    let raw = git::git(Git::Read, &place.dir, &args).await?;
    Ok((raw_files(&raw)?.into_iter())
        .map(|((from, to), path)| ((from.to_string(), to.to_string()), path.to_string()))
        .collect())
}

/// The change of the file between `base` and `head`, whose content, as git names it, was `blobs.0` and is `blobs.1`.
pub(crate) async fn file(
    place: &Place,
    base: &str,
    head: &str,
    path: &str,
    blobs: (&str, &str),
) -> Result<File, String> {
    let literal = format!(":(literal){path}");
    let mut args: Vec<&str> = vec!["diff"];
    args.extend(SAFE_DIFF);
    args.extend([base, head, "--", literal.as_str()]);
    let diff = git::bytes(&place.dir, &args).await?;
    File::of(path, blobs, &diff)
}

/// A file `git diff --raw -z` printed: the blobs it had and has, and its path.
type RawFile<'a> = ((&'a str, &'a str), &'a str);

/// The old and the new blob and the path of each file that `git diff --raw -z` printed: `:<mode> <mode> <blob> <blob>
/// <status>` and the path, each ended by a NUL. An entry that has no blobs, or a field with no path after it, is an
/// error: the file it names would be left out of what the owner is asked.
fn raw_files(raw: &str) -> Result<Vec<RawFile<'_>>, String> {
    let mut parts = raw.split('\0');
    let mut files = Vec::new();
    while let Some(fields) = parts.next() {
        let Some(path) = parts.next() else {
            // What follows the NUL that ends the last path is nothing.
            if fields.is_empty() {
                break;
            }
            return Err(format!(
                "git diff --raw ended in {fields:?}, which has no path after it"
            ));
        };
        let mut blobs = fields.split_whitespace().skip(2);
        let (Some(from), Some(to)) = (blobs.next(), blobs.next()) else {
            return Err(format!("git diff --raw gave {fields:?} for {path}, which has no blobs"));
        };
        files.push(((from, to), path));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    // What `git diff --raw -z` printed is read whole: an entry with no blob, or a field with no path after it, is an
    // error, and no file is left out of what the owner is asked. Fails where such an entry is skipped.
    #[test]
    fn a_raw_entry_git_gave_with_no_blob_or_no_path_is_an_error_and_not_a_file_left_out() {
        let whole = ":100644 100644 aaa bbb M\0AGENTS.md\0:100644 000000 ccc 0000 D\0flow/a.toml\0";
        assert_eq!(
            raw_files(whole),
            Ok(vec![(("aaa", "bbb"), "AGENTS.md"), (("ccc", "0000"), "flow/a.toml")]),
            "a deleted file has its new blob, the zeros"
        );
        assert_eq!(raw_files(""), Ok(Vec::new()), "no change is no file");
        let no_blob = ":100644 100644 M\0AGENTS.md\0";
        let why = raw_files(no_blob).expect_err("an entry with no blob");
        assert!(why.contains("AGENTS.md") && why.contains("no blob"), "{why}");
        let no_path = ":100644 100644 aaa bbb M\0AGENTS.md\0:100644 100644 ccc ddd M";
        let why = raw_files(no_path).expect_err("a field with no path");
        assert!(why.contains("no path"), "{why}");
    }
}
