//! The paths the project protects (`[protected]` of its declaration), as a work's change touches them (principle
//! `protected-files-are-the-owners`): the work says why each such change is needed, or takes it back, and the change
//! waits at the merge for the owner's yes.
//!
//! The work's own change under those paths is what its branch's head holds there that main, where the branch left it,
//! does not: each file it adds, changes or deletes; a file moved is one deleted and one added. A file's change is told
//! by its path and the lines it removes and adds, in order, with neither the lines around them nor where they stand, so
//! that main changing the same file elsewhere asks nothing again and a change of any of those lines is another change.
//! While main's file is as it was, it is told by the content the file ends with as well, so that the same lines put
//! elsewhere in the file are another change; once main's file is another, that content is main's too, and the lines
//! alone tell the change ([`Told`]).
//!
//! The owner lets each file's change merge on its own ([`held`]): one he let merge is not shown again, whatever becomes
//! of the other files, until he says of a question that asked about the file that it is to be taken back. The engine
//! asks him of the files he has not let merge by itself, in the question of `agents/asks.toml` (`[protected]`), which
//! shows each with why the work says it is needed, how many words it adds and removes and its change, and recommends
//! the option `merges` names, which lets them merge: asked again under its name where those files or their changes are
//! others, or where the work gives another reason for one while the question stands unanswered, withdrawn once the work
//! touches none of the paths, or none but what he let merge while it stands unanswered. The owner's yes to a change
//! holds while the change is the same, whatever reason is given for it after. The question is the engine's, beside what
//! the round returns, and no agent writes it.
//!
//! Why a file is changed is the work's, said in the field `protected_changes` of a return that does the cell's work,
//! under the file's path, and it stands for the file as it then is: the question asked carries it, and a later version
//! asks with it again while the file's change is as it was. As a round of a line that may change the work ends, a file
//! of the change that neither its return nor the question that stands says why of, and that the owner did not let
//! merge, is unexplained: its return is sent back for it, where it does the cell's work, and nothing is asked until no
//! file is, so that the owner is asked once, with the reasons.
//!
//! The guarantee is at the merge: the check before it looks at the change of the exact head it checks, and does not
//! pass while the owner has not let a file of that change merge, by the option `merges` names; it asks, or asks again,
//! where the question does not stand unanswered for those files, with the reasons the question that stands says and a
//! file no round explained said to have none. A look the check cannot make fails the check. As a round of a line that
//! may change the work ends, the engine looks as well, so that the owner is asked early; that question does not hold
//! the work, which goes on to its reviews by the option it recommends until the owner answers, and the check waits
//! while it stands unanswered (`asked`). A look that fails there asks nothing and sends nothing back, the check being
//! what holds the merge. Where the check itself asks, the question holds the work, as nothing else would bring the
//! owner's answer before the merge.
//!
//! Git is run with no program the repository's configuration or attributes could name, and so that neither can keep a
//! file's content out of the change shown and told: each diff compares two commits and is given as text, with no
//! external diff, no conversion and no colour, so that it runs no program and needs no look at the configuration first. A change is told by the bytes git gives,
//! never by a text made of them, which may be the same of two. Each path git gives is taken as it is, never as a
//! pattern.

use std::collections::BTreeMap;

use decide::Answered;
use decide::questions::questions;
use flow::agents::{AskProtected, fill};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use work::{Question, Way, Work};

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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Told {
    /// The content main's file has where the work's branch left main, and the content the file ends with, as git names
    /// them.
    from: String,
    to: String,
    /// The digest of the lines it removes and adds ([`told`]).
    lines: String,
}

impl Told {
    /// Whether the two are one change: the same lines, and, where main's file is the same, the same content at the end.
    fn is(&self, other: &Told) -> bool {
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

/// A file of the work's own change under the protected paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) path: String,
    /// Its change, told from any other.
    told: Told,
    /// How many words the lines its change adds hold, and those it removes.
    added: usize,
    removed: usize,
    /// Its change, as text.
    diff: String,
}

impl File {
    /// The file of this path, whose content, as git names it, was `from` and is `to`, by git's diff of it; or why its
    /// change cannot be told.
    fn of(path: &str, (from, to): (&str, &str), diff: &[u8]) -> Result<File, String> {
        let lines = told(diff);
        if lines.is_empty() {
            return Err(format!("git shows nothing of the change of {path}"));
        }
        let words = |sign: u8| -> usize {
            (lines.iter())
                .filter_map(|line| line.strip_prefix(&[sign]))
                .map(|line| service::word_count(&String::from_utf8_lossy(line)))
                .sum()
        };
        Ok(File {
            path: path.to_string(),
            told: Told {
                from: from.to_string(),
                to: to.to_string(),
                lines: work::digest_bytes(&lines.join(&b'\n')),
            },
            added: words(b'+'),
            removed: words(b'-'),
            diff: String::from_utf8_lossy(diff).trim_end().to_string(),
        })
    }
}

/// The work's own change under the protected paths, between where it left main and its head.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// Each file it touches, in the order git gives them.
    pub(crate) files: Vec<File>,
}

/// The change under the paths between `base` and `head`, as the work's worktree holds the repository; empty where the
/// project protects no path. Both diffs compare two commits, with no external diff and no conversion ([`SAFE_DIFF`]),
/// so that no program the repository's configuration names can run, and no look at the configuration is needed first.
pub(crate) async fn change(place: &Place, base: &str, head: &str, paths: &[String]) -> Result<Change, String> {
    if paths.is_empty() {
        return Ok(Change::default());
    }
    let mut args: Vec<&str> = vec!["diff"];
    args.extend(SAFE_DIFF);
    args.extend(["--raw", "-z", "--no-abbrev", base, head, "--"]);
    args.extend(paths.iter().map(String::as_str));
    let raw = git::git(Git::Read, &place.dir, &args).await?;
    let mut files = Vec::new();
    for (blobs, path) in raw_files(&raw)? {
        let literal = format!(":(literal){path}");
        let mut args: Vec<&str> = vec!["diff"];
        args.extend(SAFE_DIFF);
        args.extend([base, head, "--", literal.as_str()]);
        let diff = git::bytes(&place.dir, &args).await?;
        files.push(File::of(path, blobs, &diff)?);
    }
    Ok(Change { files })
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

/// A file's change as a version of the question keeps it.
enum Kept {
    Told(Told),
    /// The content the file ended with, as git names it, which was what told a change in a version asked before changes
    /// were told by their lines. It is read still, because the records of a work keep each version as it was asked, and
    /// the owner's yes to such a version holds while the file ends with that content.
    Ends(String),
}

impl Kept {
    /// Whether it is the change of the file as it is.
    fn is(&self, file: &File) -> bool {
        match self {
            Kept::Told(told) => told.is(&file.told),
            Kept::Ends(content) => *content == file.told.to,
        }
    }
}

/// What a question of these files keeps of them: each file's change by its path, as JSON.
fn about(files: &[&File]) -> String {
    let by_path = (files.iter()).map(|file| (file.path.clone(), json!(file.told)));
    Value::Object(by_path.collect()).to_string()
}

/// Each file's change by its path, as a version of the question keeps it ([`about`]); a version asked before changes
/// were told by their lines keeps each file's path and the content it ended with, one file to a line.
fn kept(about: &str) -> BTreeMap<String, Kept> {
    match serde_json::from_str::<BTreeMap<String, Told>>(about) {
        Ok(files) => (files.into_iter())
            .map(|(path, told)| (path, Kept::Told(told)))
            .collect(),
        // default: a version of the engine's question that cannot be read as one is read by its lines, as the earlier
        // one was.
        Err(_) => (about.lines().filter_map(|line| line.rsplit_once(' ')))
            .map(|(path, content)| (path.to_string(), Kept::Ends(content.to_string())))
            .collect(),
    }
}

/// The engine's question of the change as it stands in the work: whether it stands, the files its latest version is of,
/// why that version says each is changed, and whether that version was answered.
struct Standing {
    stands: bool,
    of: BTreeMap<String, Kept>,
    reasons: BTreeMap<String, String>,
    answered: bool,
}

fn standing(work: &Work, words: &AskProtected) -> Option<Standing> {
    let all = questions(&work.records);
    let q = all.get(words.name.as_str()).filter(|q| q.latest.engine)?;
    let (of, reasons) = match work.question(q.latest) {
        Some(Question::Asked { about, reasons, .. }) => (about.as_deref().map(kept), reasons.clone()),
        _ => (None, BTreeMap::new()),
    };
    Some(Standing {
        stands: q.stands(),
        // default: a latest version of the engine's question that is not an ask has no change it is about, so the
        // question does not stay and is asked again.
        of: of.unwrap_or_default(),
        reasons,
        answered: q.answer.is_some(),
    })
}

impl Standing {
    /// Whether it stands of the file's change as it is.
    fn of(&self, file: &File) -> bool {
        self.stands && self.of.get(&file.path).is_some_and(|kept| kept.is(file))
    }

    /// Whether it stands of the changes of these files as they are, and of no other.
    fn of_all(&self, files: &[&File]) -> bool {
        self.of.len() == files.len() && files.iter().all(|file| self.of(file))
    }
}

/// The files of the change the owner has not let merge, in the change's order. He let one merge where he answered a
/// question that asked about its change as it is with the option `merges` names, and answered none that asked about the
/// file with another option since: that option takes back the whole change of each file it is asked about.
pub(crate) fn held<'c>(work: &Work, words: &AskProtected, change: &'c Change) -> Vec<&'c File> {
    let records = &work.records;
    let mut answers: Vec<&Answered> = (records.answers.iter()).filter(|a| a.question == words.name).collect();
    answers.sort_by_key(|answer| answer.at);
    let answered: Vec<(BTreeMap<String, Kept>, bool)> = (answers.into_iter())
        .filter_map(|answer| {
            let version =
                (records.questions.iter()).find(|q| q.engine && q.name == answer.question && q.at == answer.version)?;
            match work.question(version)? {
                Question::Asked { about, .. } => Some((kept(about.as_deref()?), answer.option == words.merges)),
                Question::Withdrawn { .. } => None,
            }
        })
        .collect();
    let merges = |file: &File| {
        (answered.iter()).fold(false, |merges, (files, lets)| match files.get(&file.path) {
            Some(kept) => *lets && (merges || kept.is(file)),
            None => merges,
        })
    };
    change.files.iter().filter(|file| !merges(file)).collect()
}

/// Why the work changes each of these files, by its path: as `given` says it, a return's `protected_changes`, where it
/// says it; else as the question that stands says it of the file's change as it is. A file of which neither says, or
/// says nothing but whitespace, has none.
fn reasons(standing: Option<&Standing>, files: &[&File], given: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let said = |why: &&String| !why.trim().is_empty();
    let mut reasons = BTreeMap::new();
    for file in files {
        let returned = given.get(&file.path).filter(said);
        let standing_says = (standing.filter(|s| s.of(file)))
            .and_then(|s| s.reasons.get(&file.path))
            .filter(said);
        if let Some(why) = returned.or(standing_says) {
            reasons.insert(file.path.clone(), why.trim().to_string());
        }
    }
    reasons
}

/// What the engine asks of the change, where it is to ask anything, as the check before the merge asks it: of the files
/// the owner has not let merge ([`held`]), each with why the work changes it as `given` or the question that stands
/// says it ([`reasons`]), the question asked, or asked anew where the one that stands is of other files or other
/// changes of them, or is answered, or says other reasons; where there is none of them, the question that stands
/// withdrawn, where the work's change is empty, or where it is unanswered, so that nothing waits on an answer about a
/// change that is gone. None where the question stands unanswered of these very changes with these reasons, and where
/// the owner let every file merge and none stands unanswered, whatever reasons are given since.
pub(crate) fn asking(
    work: &Work,
    words: &AskProtected,
    change: &Change,
    given: &BTreeMap<String, String>,
) -> Option<Question> {
    let standing = standing(work, words);
    let held = held(work, words, change);
    let reasons = reasons(standing.as_ref(), &held, given);
    asked(standing.as_ref(), words, change, &held, reasons, true)
}

/// What [`asking`] says, of a change and of the files of it the owner has not let merge, with the reasons of those; the
/// question, where one is asked, holds the work or not, as `waits` says.
fn asked(
    standing: Option<&Standing>,
    words: &AskProtected,
    change: &Change,
    held: &[&File],
    reasons: BTreeMap<String, String>,
    waits: bool,
) -> Option<Question> {
    if held.is_empty() {
        let gone = |s: &&Standing| s.stands && (change.files.is_empty() || !s.answered);
        return standing.filter(gone).map(|_| Question::Withdrawn {
            name: words.name.clone(),
            why: words.withdrawn.clone(),
        });
    }
    if standing.is_some_and(|s| s.of_all(held) && !s.answered && s.reasons == reasons) {
        return None;
    }
    let files: Vec<String> = (held.iter())
        .map(|file| {
            // default: a file with no reason is shown with the engine's own words for none (`no_reason`), not as
            // explained.
            let why = reasons.get(&file.path).unwrap_or(&words.no_reason);
            let (added, removed) = (file.added.to_string(), file.removed.to_string());
            let places = [
                ("path", file.path.as_str()),
                ("added", added.as_str()),
                ("removed", removed.as_str()),
                ("why", why.as_str()),
                ("diff", file.diff.as_str()),
            ];
            fill(&words.file, &places)
        })
        .collect();
    let ask = fill(&words.ask, &[("files", &files.join("\n\n"))]);
    Some(Question::Asked {
        name: words.name.clone(),
        waits,
        recommends: Some(words.merges),
        ask,
        options: (words.options.iter())
            .map(|o| Way {
                does: o.does.clone(),
                follows: o.follows.clone(),
            })
            .collect(),
        about: Some(about(held)),
        reasons,
    })
}

/// What the engine finds of the work's change under the protected paths as a round ends.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// What it asks the owner, where it asks anything.
    pub(crate) asks: Option<Question>,
    /// The path of each file of the change of which neither the return nor the question that stands says why, and that
    /// the owner did not let merge, where the return does the cell's work, which is sent back for them.
    pub(crate) unexplained: Vec<String>,
}

/// What the engine finds of the work's change under the protected paths at the head of its branch as a round ends,
/// the round's return saying why the work changes each file where it does the cell's work (`given`), none where it
/// only asks for calls: the early notice of what the check before the merge holds the work to. Where a file the owner
/// has not let merge has no reason ([`reasons`]), nothing is asked, and a return that does the cell's work is sent back
/// for each such file; one that asks for calls cannot say why, and the round of its run that does the cell's work is
/// held to it. The change is taken from `base`, where the work's branch left main, which a project that protects no
/// path is not given.
pub(crate) async fn look(
    place: &Place,
    base: Option<&str>,
    paths: &[String],
    words: &AskProtected,
    work: &Work,
    given: Option<&BTreeMap<String, String>>,
) -> Result<Looked, String> {
    let change = match base {
        Some(base) => change(place, base, &place.reference(), paths).await?,
        None if paths.is_empty() => Change::default(),
        None => {
            return Err("the protected paths were to be looked at without where the work's branch left main".into());
        }
    };
    let none = BTreeMap::new();
    let standing = standing(work, words);
    let held = held(work, words, &change);
    // default: no given reasons means the round only asks for calls, which the doc states, and the unexplained files
    // are then not held to it.
    let reasons = reasons(standing.as_ref(), &held, given.unwrap_or(&none));
    let unexplained: Vec<String> = (held.iter())
        .filter(|file| !reasons.contains_key(&file.path))
        .map(|file| file.path.clone())
        .collect();
    if !unexplained.is_empty() {
        let unexplained = if given.is_some() { unexplained } else { Vec::new() };
        return Ok(Looked {
            asks: None,
            unexplained,
        });
    }
    Ok(Looked {
        asks: asked(standing.as_ref(), words, &change, &held, reasons, false),
        unexplained: Vec::new(),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use decide::{Answered, Questioned, Returned, RunId, Seq, Started};
    use store::WorkNumber;
    use work::Back;

    use super::*;
    use crate::git::tests::{Repo, commit, marking, run};

    const WORK: WorkNumber = WorkNumber(1);

    /// The work's own change under the protected paths at this commit, against where it left main as `main` holds it.
    pub(crate) async fn change_at(place: &Place, main: &str, head: &str, paths: &[String]) -> Result<Change, String> {
        if paths.is_empty() {
            return Ok(Change::default());
        }
        let base = git::git(Git::Read, &place.dir, &["merge-base", main, head]).await?;
        change(place, &base, head, paths).await
    }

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

    /// The paths the tests' project protects.
    fn paths() -> Vec<String> {
        vec!["AGENTS.md".to_string(), "flow/".to_string()]
    }

    /// The question's words, as the repository's flow files write them.
    fn words() -> AskProtected {
        crate::acts::beside().asks.protected
    }

    /// What the question says of a file before its change, by the words: the part of `file` up to `{diff}`, filled with
    /// the file's path, the words the lines its change adds and those it removes hold, and why.
    fn file_head(path: &str, added: usize, removed: usize, why: &str) -> String {
        let (added, removed) = (added.to_string(), removed.to_string());
        let words = words();
        let head = words.file.split("{diff}").next().expect("the words give the change");
        let places = [
            ("path", path),
            ("added", added.as_str()),
            ("removed", removed.as_str()),
            ("why", why),
        ];
        fill(head, &places)
    }

    /// What the question says before its files, by the words.
    fn opening() -> String {
        words()
            .ask
            .split("{files}")
            .next()
            .expect("the words give the files")
            .to_string()
    }

    /// Why a return says the work changes each of these files, by its path.
    fn because(said: &[(&str, &str)]) -> BTreeMap<String, String> {
        (said.iter())
            .map(|(path, why)| (path.to_string(), why.to_string()))
            .collect()
    }

    /// A reason for each file the tests change under the protected paths.
    fn every_reason() -> BTreeMap<String, String> {
        because(&[
            ("AGENTS.md", "The guide must say it."),
            ("flow/cell.toml", "The flow needs the cell."),
        ])
    }

    /// A started work, its place.
    async fn started() -> (Repo, Place) {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        (repo, started.place)
    }

    /// Writes the file in the directory, its own directory made where it has none, and commits it.
    fn commits(dir: &std::path::Path, file: &str, text: &str) {
        if let Some(parent) = dir.join(file).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        commit(dir, file, text);
    }

    /// What the engine finds as a round ends with the work's branch as it is, the round's return saying this of why,
    /// none where it only asks for calls.
    async fn found(
        repo: &Repo,
        place: &Place,
        work: &Work,
        given: Option<&BTreeMap<String, String>>,
    ) -> Result<Looked, String> {
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await?;
        look(place, Some(&base), &paths(), &words(), work, given).await
    }

    /// What the engine asks as a round ends with the work's branch as it is, its return saying why of every file the
    /// tests change, so that nothing is unexplained.
    async fn looked(repo: &Repo, place: &Place, work: &Work) -> Result<Option<Question>, String> {
        let looked = found(repo, place, work, Some(&every_reason())).await?;
        assert_eq!(looked.unexplained, Vec::<String>::new(), "every file has its reason");
        Ok(looked.asks)
    }

    /// A work whose one run's round ended with the engine asking the question, kept as the loop keeps it, answered
    /// with this option where one is given.
    pub(crate) fn asked_with(question: Question, answer: Option<u64>) -> Work {
        asked_in_turn(&[(question, answer)])
    }

    /// A work whose runs' rounds each ended with the engine asking one of these questions, in turn, kept as the loop
    /// keeps them, each answered with this option where one is given before the next was asked.
    fn asked_in_turn(questions: &[(Question, Option<u64>)]) -> Work {
        let mut work = Work::default();
        for (run, (question, answer)) in (1..).map(RunId).zip(questions) {
            let at = |n: u64| Seq(run.0 * 4 + n);
            work.records.started.push(Started {
                run,
                cell: "build".into(),
                at: at(0),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.returned.push(Returned {
                run,
                at: at(1),
                calls_line: None,
            });
            let withdrawn = matches!(question, Question::Withdrawn { .. });
            work.records.questions.push(Questioned {
                name: question.name().to_string(),
                cell: "build".into(),
                run,
                engine: true,
                waits: !withdrawn,
                withdrawn,
                at: at(2),
            });
            if let Some(option) = *answer {
                work.records.answers.push(Answered {
                    question: question.name().to_string(),
                    version: at(2),
                    option,
                    why: None,
                    at: at(3),
                });
            }
            let back = Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Default::default(),
                engine: vec![question.clone()],
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                protected: Default::default(),
            };
            work.back.insert((run, 1), back);
        }
        work
    }

    /// The option that lets the change merge, and the one that takes it back.
    fn options() -> (u64, u64) {
        let merges = words().merges;
        (merges, if merges == 1 { 2 } else { 1 })
    }

    /// The path of each file of the work's change the owner has not let merge, as the check before the merge looks.
    async fn holds(place: &Place, work: &Work) -> Vec<String> {
        let head = place.reference();
        let change = change_at(place, "main", &head, &paths()).await.unwrap();
        let held = held(work, &words(), &change);
        held.into_iter().map(|file| file.path.clone()).collect()
    }

    /// The path of each file the question is of.
    fn files_of(question: &Question) -> Vec<String> {
        match question {
            Question::Asked { about, .. } => kept(about.as_deref().unwrap_or_default()).into_keys().collect(),
            Question::Withdrawn { .. } => panic!("it asks nothing: {question:?}"),
        }
    }

    /// The question asked as a round ends with the work's branch as it is.
    async fn question(repo: &Repo, place: &Place, work: &Work) -> Question {
        (looked(repo, place, work).await.unwrap()).expect("the owner is asked")
    }

    /// A started work of a project whose main holds the file.
    async fn started_on(file: &str, text: &str) -> (Repo, Place) {
        let repo = Repo::new("true");
        commits(&repo.project.repo, file, text);
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        (repo, started.place)
    }

    /// Twelve lines, `1` to `12`, with a line in the place of some of them.
    fn lines_with(others: &[(usize, &str)]) -> String {
        (1..=12)
            .map(|n| match others.iter().find(|(at, _)| *at == n) {
                Some((_, text)) => format!("{text}\n"),
                None => format!("{n}\n"),
            })
            .collect()
    }

    #[tokio::test]
    async fn a_change_that_touches_no_protected_path_asks_nothing() {
        let (repo, place) = started().await;
        commits(&place.dir, "greeting.txt", "Hello, you.\n");
        commits(&place.dir, "flows/not.toml", "x = 1\n");
        let nothing = found(&repo, &place, &Work::default(), Some(&BTreeMap::new())).await;
        assert_eq!(nothing, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn a_change_that_touches_a_protected_path_is_asked_of_the_owner_with_each_file_s_reason_above_its_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        commits(&place.dir, "greeting.txt", "Hello, you.\n");
        let Ok(Some(Question::Asked {
            name,
            waits,
            recommends,
            ask,
            options,
            about,
            reasons,
        })) = looked(&repo, &place, &Work::default()).await
        else {
            panic!("nothing is asked");
        };
        assert_eq!(name, "protected_files");
        assert!(!waits, "asked as a round ends, the question does not hold the work");
        assert_eq!(
            recommends,
            Some(words().merges),
            "it recommends letting the change merge"
        );
        // Each file, with its reason in the work's words, and then its own change.
        let guide_head = file_head("AGENTS.md", 1, 0, "The guide must say it.");
        let (guide, cell) = (
            ask.find(&guide_head).expect(&ask),
            ask.find(&file_head("flow/cell.toml", 3, 0, "The flow needs the cell."))
                .expect(&ask),
        );
        assert!(ask.starts_with(&format!("{}{guide_head}", opening())), "{ask}");
        let (rules, title) = (
            ask.find("+Rules.").expect(&ask),
            ask.find("+title = \"A cell\"").expect(&ask),
        );
        assert!(guide < rules && rules < cell && cell < title, "{ask}");
        assert!(!ask.contains("greeting.txt"), "only what is protected is shown: {ask}");
        assert_eq!(options.len(), 2);
        assert_eq!(reasons, every_reason(), "the question keeps why of each file");
        let about = about.expect("the question says what change it is of");
        let files: Vec<String> = kept(&about).into_keys().collect();
        assert_eq!(files, ["AGENTS.md", "flow/cell.toml"], "{about}");
    }

    #[tokio::test]
    async fn a_return_that_changes_a_protected_file_and_says_not_why_is_sent_back_for_it_and_nothing_is_asked() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let work = Work::default();
        let none = found(&repo, &place, &work, Some(&BTreeMap::new())).await.unwrap();
        assert_eq!(none.asks, None, "nothing is asked before the work says why");
        assert_eq!(none.unexplained, ["AGENTS.md", "flow/cell.toml"]);
        // A reason of one file leaves the other unexplained, and a reason of nothing but whitespace is none.
        let said = because(&[("AGENTS.md", "The guide must say it."), ("flow/cell.toml", "  \n")]);
        let one = found(&repo, &place, &work, Some(&said)).await.unwrap();
        assert_eq!((one.asks, one.unexplained), (None, vec!["flow/cell.toml".to_string()]));
        // A reason of a file the work does not change explains nothing.
        let elsewhere = because(&[
            ("flow/other.toml", "Not changed."),
            ("AGENTS.md", "The guide must say it."),
        ]);
        let other = found(&repo, &place, &work, Some(&elsewhere)).await.unwrap();
        assert_eq!(other.unexplained, ["flow/cell.toml"]);
        // A return that only asks for calls cannot say why, and is not sent back for it; nothing is asked either.
        assert_eq!(found(&repo, &place, &work, None).await, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn a_change_taken_back_in_the_work_asks_nothing_and_needs_no_reason() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
        let nothing = found(&repo, &place, &Work::default(), Some(&BTreeMap::new())).await;
        assert_eq!(nothing, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn the_same_change_is_asked_once_and_another_change_asks_again() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(first.clone(), None);
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        // A commit elsewhere leaves the change as it was.
        commits(&place.dir, "greeting.txt", "Hello, you.\n");
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        let again = looked(&repo, &place, &work).await.unwrap();
        let Some(Question::Asked { ask, about, .. }) = again else {
            panic!("another change is not asked: {again:?}");
        };
        assert!(ask.contains("+Other rules."), "{ask}");
        let Question::Asked { about: before, .. } = &first else {
            panic!("the first is asked");
        };
        assert_ne!(&about, before);
    }

    #[tokio::test]
    async fn a_reason_stands_for_the_file_as_it_is_and_a_file_changed_again_needs_its_own() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = because(&[("AGENTS.md", "The guide must say it.")]);
        let asked = found(&repo, &place, &Work::default(), Some(&first))
            .await
            .unwrap()
            .asks
            .unwrap();
        for answer in [None, Some(words().merges)] {
            let work = asked_with(asked.clone(), answer);
            // A later round that says nothing of the file as it is, or says the same, asks nothing.
            assert_eq!(
                found(&repo, &place, &work, Some(&BTreeMap::new())).await,
                Ok(Looked::default())
            );
            assert_eq!(found(&repo, &place, &work, Some(&first)).await, Ok(Looked::default()));
        }
        // Changed again, the file needs a reason of its own, and is asked anew with it.
        let work = asked_with(asked.clone(), Some(words().merges));
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        let none = found(&repo, &place, &work, Some(&BTreeMap::new())).await.unwrap();
        assert_eq!((none.asks, none.unexplained), (None, vec!["AGENTS.md".to_string()]));
        let second = because(&[("AGENTS.md", "The rules changed again.")]);
        let anew = found(&repo, &place, &work, Some(&second)).await.unwrap();
        let Some(Question::Asked { ask, reasons, .. }) = anew.asks else {
            panic!("the change made again is not asked: {anew:?}");
        };
        assert!(
            ask.contains(&file_head("AGENTS.md", 2, 0, "The rules changed again.")),
            "{ask}"
        );
        assert!(!ask.contains("The guide must say it."), "{ask}");
        assert_eq!(reasons, second);
    }

    // Another reason for the file as it is asks anew while the question stands unanswered, and lets nothing merge
    // before the answer; the owner's yes to the change holds whatever reason a round gives after it, so that the same
    // change is not asked again. A yes given to a question with no reason was asked again for the reason a later round
    // gave (work 9).
    #[tokio::test]
    async fn another_reason_asks_anew_while_the_question_stands_unanswered_and_a_yes_holds_whatever_reason_follows() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = because(&[("AGENTS.md", "The guide must say it.")]);
        let asked = found(&repo, &place, &Work::default(), Some(&first))
            .await
            .unwrap()
            .asks
            .unwrap();
        let other = because(&[("AGENTS.md", "The guide must say it, and why.")]);
        let waiting = asked_with(asked.clone(), None);
        let anew = found(&repo, &place, &waiting, Some(&other)).await.unwrap().asks;
        let Some(question @ Question::Asked { .. }) = anew else {
            panic!("another reason is not asked: {anew:?}");
        };
        let again = file_head("AGENTS.md", 1, 0, "The guide must say it, and why.");
        assert!(matches!(&question, Question::Asked { ask, .. } if ask.contains(&again)));
        assert_eq!(
            holds(&place, &asked_with(question, None)).await,
            ["AGENTS.md"],
            "asked anew, it stands unanswered"
        );
        let let_it = asked_with(asked, Some(words().merges));
        assert_eq!(found(&repo, &place, &let_it, Some(&other)).await, Ok(Looked::default()));
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        // The check's question says no reason: a reason a round gives after the owner's yes to it asks nothing.
        let unexplained = asking(&Work::default(), &words(), &change, &BTreeMap::new()).unwrap();
        let let_it = asked_with(unexplained, Some(words().merges));
        assert_eq!(found(&repo, &place, &let_it, Some(&first)).await, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn the_check_asks_with_the_reasons_the_question_says_and_says_a_file_no_round_explained_has_none() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        let Some(Question::Asked { ask, reasons, .. }) = asking(&Work::default(), &words(), &change, &BTreeMap::new())
        else {
            panic!("nothing is asked");
        };
        let says_none = format!("{}diff --git", file_head("AGENTS.md", 1, 0, &words().no_reason));
        assert!(ask.contains(&says_none), "{ask}");
        assert!(reasons.is_empty());
        // The owner's yes to it as it is needs no reason after it: a later round is not sent back, and nothing is asked.
        let backstop = asking(&Work::default(), &words(), &change, &BTreeMap::new()).unwrap();
        let let_it = asked_with(backstop.clone(), Some(words().merges));
        assert_eq!(
            found(&repo, &place, &let_it, Some(&BTreeMap::new())).await,
            Ok(Looked::default())
        );
        // Any other answer leaves the work to say why, or take it back.
        let other = if words().merges == 1 { 2 } else { 1 };
        let no = found(
            &repo,
            &place,
            &asked_with(backstop, Some(other)),
            Some(&BTreeMap::new()),
        )
        .await;
        assert_eq!(no.unwrap().unexplained, ["AGENTS.md"]);
        // Of a change the question that stands says why, the check asks again, where it must, with that reason.
        let first = because(&[("AGENTS.md", "The guide must say it.")]);
        let asked = found(&repo, &place, &Work::default(), Some(&first))
            .await
            .unwrap()
            .asks
            .unwrap();
        let other = if words().merges == 1 { 2 } else { 1 };
        let taken_back = asked_with(asked, Some(other));
        let Some(Question::Asked { ask, .. }) = asking(&taken_back, &words(), &change, &BTreeMap::new()) else {
            panic!("the change is not asked anew");
        };
        assert!(
            ask.contains(&file_head("AGENTS.md", 1, 0, "The guide must say it.")),
            "{ask}"
        );
    }

    #[tokio::test]
    async fn main_moving_on_asks_nothing_again_where_the_works_own_change_is_the_same() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let first = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(first, None);
        // Main changes a protected file the work does not touch, and another file.
        commits(&repo.project.repo, "AGENTS.md", "Main's rules.\n");
        commits(&repo.project.repo, "greeting.txt", "Hello from main.\n");
        assert_eq!(looked(&repo, &place, &work).await, Ok(None), "before main is taken in");
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        assert_eq!(looked(&repo, &place, &work).await, Ok(None), "after main is taken in");
        let none = found(&repo, &place, &work, Some(&BTreeMap::new())).await;
        assert_eq!(
            none,
            Ok(Looked::default()),
            "main's change is no change of the work's to explain"
        );
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        let files: Vec<&str> = change.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(files, ["flow/cell.toml"], "main's own change is not the work's");
    }

    #[tokio::test]
    async fn a_change_taken_back_withdraws_the_question_that_stands_and_asks_nothing_once_withdrawn() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
        let work = asked_with(asked, None);
        let withdrawn = found(&repo, &place, &work, Some(&BTreeMap::new())).await;
        assert_eq!(
            withdrawn,
            Ok(Looked {
                asks: Some(Question::Withdrawn {
                    name: "protected_files".to_string(),
                    why: words().withdrawn,
                }),
                unexplained: Vec::new(),
            })
        );
        let work = asked_with(withdrawn.unwrap().asks.unwrap(), None);
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        assert_eq!(looked(&repo, &place, &Work::default()).await, Ok(None));
        // Made again as it was, the change is not explained by the question withdrawn.
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let again = found(&repo, &place, &work, Some(&BTreeMap::new())).await.unwrap();
        assert_eq!(again.unexplained, ["flow/cell.toml"]);
    }

    #[tokio::test]
    async fn only_the_option_that_lets_it_merge_lets_this_very_change_merge_and_any_other_asks_anew() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        let (words, none) = (words(), BTreeMap::new());
        let unanswered = asked_with(asked.clone(), None);
        assert_eq!(holds(&place, &unanswered).await, ["AGENTS.md"], "not answered");
        assert_eq!(
            asking(&unanswered, &words, &change, &none),
            None,
            "it stands unanswered"
        );
        let let_it = asked_with(asked.clone(), Some(words.merges));
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        assert_eq!(asking(&let_it, &words, &change, &none), None);
        let taken_back = asked_with(asked, Some(options().1));
        assert_eq!(
            holds(&place, &taken_back).await,
            ["AGENTS.md"],
            "another option is no yes"
        );
        let anew = asking(&taken_back, &words, &change, &none);
        assert_eq!(
            files_of(&anew.expect("the change still there is asked anew")),
            ["AGENTS.md"]
        );
        // A yes to this change lets no other merge.
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        assert_eq!(holds(&place, &let_it).await, ["AGENTS.md"]);
    }

    // Main changing the file the work's change is in, above it and below it, asks nothing again, whether the question
    // stands unanswered or the owner let the change merge; a line of the work's own change that is another does.
    #[tokio::test]
    async fn main_changing_the_same_file_elsewhere_asks_nothing_again_and_another_line_of_the_works_change_does() {
        let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(6, "six")]));
        let asked = question(&repo, &place, &Work::default()).await;
        commits(
            &repo.project.repo,
            "flow/cell.toml",
            &lines_with(&[(1, "main's\nand more"), (11, "eleven")]),
        );
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let (merges, _) = options();
        for answer in [None, Some(merges)] {
            let work = asked_with(asked.clone(), answer);
            let nothing = found(&repo, &place, &work, Some(&BTreeMap::new())).await;
            assert_eq!(nothing, Ok(Looked::default()), "{answer:?}");
        }
        let let_it = asked_with(asked, Some(merges));
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        let another = lines_with(&[(1, "main's\nand more"), (6, "six "), (11, "eleven")]);
        commits(&place.dir, "flow/cell.toml", &another);
        assert_eq!(holds(&place, &let_it).await, ["flow/cell.toml"]);
        assert_eq!(files_of(&question(&repo, &place, &let_it).await), ["flow/cell.toml"]);
    }

    // The same line added elsewhere in the file, main's file being as it was, is another change: in a file of settings
    // it may be a setting of another thing.
    #[tokio::test]
    async fn the_same_lines_put_elsewhere_in_the_file_are_another_change() {
        let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(3, "3\nlimit = 5")]));
        let let_it = asked_with(question(&repo, &place, &Work::default()).await, Some(options().0));
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(9, "9\nlimit = 5")]));
        assert_eq!(holds(&place, &let_it).await, ["flow/cell.toml"]);
    }

    // Each file is let merge on its own: one let merge is not shown again beside another, the merge is held for the
    // other alone, and nothing is asked or withdrawn once each is let merge, by whichever question.
    #[tokio::test]
    async fn each_file_is_let_merge_on_its_own_and_one_let_merge_is_not_shown_again() {
        let (repo, place) = started().await;
        let (merges, _) = options();
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = question(&repo, &place, &Work::default()).await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let work = asked_with(first.clone(), Some(merges));
        assert_eq!(holds(&place, &work).await, ["flow/cell.toml"]);
        // Only the file not let merge needs a reason, and is asked about.
        let none = found(&repo, &place, &work, Some(&BTreeMap::new())).await.unwrap();
        assert_eq!(none.unexplained, ["flow/cell.toml"]);
        let second = question(&repo, &place, &work).await;
        assert_eq!(files_of(&second), ["flow/cell.toml"]);
        let Question::Asked { ask, reasons, .. } = &second else {
            panic!("it is asked");
        };
        assert!(!ask.contains("AGENTS.md"), "{ask}");
        assert_eq!(reasons.keys().collect::<Vec<_>>(), ["flow/cell.toml"]);
        let waiting = asked_in_turn(&[(first.clone(), Some(merges)), (second.clone(), None)]);
        assert_eq!(holds(&place, &waiting).await, ["flow/cell.toml"]);
        assert_eq!(looked(&repo, &place, &waiting).await, Ok(None), "asked once");
        let both = asked_in_turn(&[(first.clone(), Some(merges)), (second.clone(), Some(merges))]);
        assert_eq!(holds(&place, &both).await, Vec::<String>::new());
        assert_eq!(
            found(&repo, &place, &both, Some(&BTreeMap::new())).await,
            Ok(Looked::default())
        );
        // What the question that stands unanswered is of is gone and the rest is let merge: nothing waits on an answer.
        run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
        let gone = looked(&repo, &place, &waiting).await;
        assert!(matches!(&gone, Ok(Some(Question::Withdrawn { .. }))), "{gone:?}");
        assert_eq!(
            looked(&repo, &place, &both).await,
            Ok(None),
            "an answer waits for nothing"
        );
    }

    // The option that takes a change back takes back the whole change of the file it is asked about, so it ends an
    // earlier yes to the file too, until a later yes; a file the question did not ask about keeps its own.
    #[tokio::test]
    async fn the_latest_answer_about_a_file_decides_and_another_file_keeps_its_own() {
        let (repo, place) = started().await;
        let (merges, takes_back) = options();
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let first = (question(&repo, &place, &Work::default()).await, Some(merges));
        commits(&place.dir, "AGENTS.md", "Rules.\nMore rules.\n");
        let more = question(&repo, &place, &asked_with(first.0.clone(), first.1)).await;
        assert_eq!(files_of(&more), ["AGENTS.md"]);
        let second = (more, Some(takes_back));
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let taken_back = asked_in_turn(&[first.clone(), second.clone()]);
        assert_eq!(holds(&place, &taken_back).await, ["AGENTS.md"]);
        let again = question(&repo, &place, &taken_back).await;
        assert_eq!(files_of(&again), ["AGENTS.md"]);
        let let_it = asked_in_turn(&[first, second, (again, Some(merges))]);
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
    }

    // A version asked before changes were told by their lines keeps each file's path and the content it ended with:
    // the owner's yes to it holds for a file while it ends with that content, and for no other.
    #[tokio::test]
    async fn a_yes_to_a_question_kept_before_changes_were_told_by_their_lines_holds_while_the_file_is_as_it_was() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        commits(&place.dir, "flow/a cell.toml", "title = \"A cell\"\n");
        let said = because(&[("AGENTS.md", "It must."), ("flow/a cell.toml", "It must.")]);
        let mut asked = found(&repo, &place, &Work::default(), Some(&said))
            .await
            .unwrap()
            .asks
            .unwrap();
        let content = |path: &str| run(&place.dir, &["rev-parse", &format!("HEAD:{path}")]);
        if let Question::Asked { about, .. } = &mut asked {
            let lines = ["AGENTS.md", "flow/a cell.toml"].map(|path| format!("{path} {}", content(path)));
            *about = Some(lines.join("\n"));
        }
        let work = asked_with(asked, Some(options().0));
        assert_eq!(holds(&place, &work).await, Vec::<String>::new());
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        assert_eq!(holds(&place, &work).await, ["AGENTS.md"]);
    }

    // What tells a file's change, against what git's diff format says of each line: the lines removed and added and
    // git's word of a file's mode, byte for byte, and nothing else. Two diffs are one change or they are not.
    #[test]
    fn a_change_is_told_by_its_lines_byte_for_byte_and_by_nothing_around_them() {
        const HEAD: &str = "diff --git a/f b/f\nindex 1..2 100644\n--- a/f\n+++ b/f\n";
        let of = |diff: &[u8]| File::of("f", ("1", "2"), diff).unwrap().told.lines;
        let hunk = |lines: &str| of(format!("{HEAD}@@ -1,3 +1,3 @@ [a]\n{lines}").as_bytes());
        let change = hunk(" a\n-b\n+c\n d\n");
        for (same, what) in [
            (" x\n-b\n+c\n\n", "other lines around it, an empty one among them"),
            ("-b\n@@ -90 +91 @@ [z]\n+c\n", "its lines in two places"),
            (
                "-b\n+c\n d\n\\ No newline at end of file\n",
                "a line around it that ends the file with no line break",
            ),
        ] {
            assert_eq!(hunk(same), change, "{what}");
        }
        for (other, what) in [
            ("-b\n+c \n", "a space at a line's end"),
            ("-b\n+c\r\n", "another line break"),
            (
                "-b\n+c\n\\ No newline at end of file\n",
                "no line break at the file's end",
            ),
            ("+c\n-b\n", "another order"),
            ("-b\n+c\n+\n", "an empty line more"),
            ("-b\n+c\n--- a/f\n", "a removed line that reads as git's own"),
            (
                "-b\n+c\ndiff --git a/f b/f\nnew file mode 120000\n",
                "a link in its place",
            ),
        ] {
            assert_ne!(hunk(other), change, "{what}");
        }
        // A mode is a change with no line; a byte that is no text is told from another such.
        let mode = |now: &str| of(format!("diff --git a/f b/f\nold mode 100644\nnew mode {now}\n").as_bytes());
        assert_ne!(mode("100755"), mode("120000"));
        let byte = |byte: u8| of(&[HEAD.as_bytes(), b"@@ -1 +1 @@\n-a\n+", &[byte, b'\n']].concat());
        assert_ne!(byte(0xfe), byte(0xff));
        // A change nothing tells is refused, never told as no change.
        assert!(File::of("f", ("1", "2"), b"").is_err());
    }

    // The repository's configuration, which a work's agent could write, changes nothing of what the look sees: colour
    // would hide each line's sign, and a submodule left out is a change not seen.
    #[tokio::test]
    async fn the_repositorys_configuration_hides_no_change() {
        let (repo, place) = started().await;
        for (key, value) in [("color.diff", "always"), ("diff.ignoreSubmodules", "all")] {
            run(&repo.project.repo, &["config", key, value]);
        }
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let of = |commit: char| format!("160000,{},flow/sub", commit.to_string().repeat(40));
        run(&place.dir, &["update-index", "--add", "--cacheinfo", &of('1')]);
        run(&place.dir, &["commit", "-q", "-m", "Add a submodule"]);
        let change = || async {
            let head = place.reference();
            change_at(&place, "main", &head, &paths()).await.unwrap()
        };
        let first = change().await;
        let lines: Vec<&str> = first
            .files
            .iter()
            .map(|file| file.diff.lines().last().unwrap())
            .collect();
        assert_eq!(lines[0], "+Rules.");
        assert_eq!(lines[1], format!("+Subproject commit {}", "1".repeat(40)));
        let others = |change: &Change| -> Vec<Told> { change.files.iter().map(|file| file.told.clone()).collect() };
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        run(&place.dir, &["update-index", "--cacheinfo", &of('2')]);
        run(&place.dir, &["commit", "-q", "-m", "Move the submodule"]);
        let second = change().await;
        for (was, is) in others(&first).iter().zip(others(&second)) {
            assert!(!was.is(&is), "{was:?}");
        }
        assert_eq!(second.files.len(), 2);
    }

    #[tokio::test]
    async fn a_project_that_protects_no_path_asks_nothing() {
        let (_repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = look(&place, None, &[], &words(), &Work::default(), Some(&BTreeMap::new())).await;
        assert_eq!(asked, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn an_external_diff_allowed_by_the_project_is_still_not_run() {
        let (mut repo, place) = started().await;
        repo.project.allowed_config = vec!["diff.external".to_string()];
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let marked = repo.data.join("external-ran");
        let program = repo.data.join("external");
        marking(&program, &marked);
        run(
            &repo.project.repo,
            &["config", "diff.external", &program.display().to_string()],
        );
        let asked = looked(&repo, &place, &Work::default()).await;
        assert!(
            matches!(&asked, Ok(Some(Question::Asked { ask, .. })) if ask.contains("+Rules.")),
            "{asked:?}"
        );
        assert!(!marked.exists(), "the external diff was run");
    }

    #[tokio::test]
    async fn attributes_that_hide_a_files_diff_do_not_hide_it_from_the_owner() {
        let (repo, place) = started().await;
        commits(&place.dir, ".gitattributes", "flow/** -diff\nAGENTS.md -diff\n");
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let asked = looked(&repo, &place, &Work::default()).await;
        let Ok(Some(Question::Asked { ask, .. })) = asked else {
            panic!("nothing is asked: {asked:?}");
        };
        assert!(ask.contains("+title = \"A cell\""), "the content is shown: {ask}");
        assert!(!ask.contains("Binary files"), "{ask}");
    }

    #[tokio::test]
    async fn a_path_that_reads_as_a_pattern_is_shown_as_the_file_it_is() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/a*.toml", "star = true\n");
        commits(&place.dir, "flow/ab.toml", "plain = true\n");
        let said = because(&[("flow/a*.toml", "A star."), ("flow/ab.toml", "Plain.")]);
        let asked = found(&repo, &place, &Work::default(), Some(&said)).await.unwrap().asks;
        let Some(Question::Asked { ask, .. }) = asked else {
            panic!("nothing is asked: {asked:?}");
        };
        let (star, plain) = (
            ask.find(&file_head("flow/a*.toml", 2, 0, "A star.")).expect(&ask),
            ask.find(&file_head("flow/ab.toml", 2, 0, "Plain.")).expect(&ask),
        );
        let shown = &ask[star..plain];
        assert!(
            shown.contains("+star = true") && !shown.contains("+plain = true"),
            "{ask}"
        );
    }

    /// The words of the real flow this repository runs, read from `flow/agents/asks.toml`, as `acts`'s tests
    /// read them: not the small flow's own words, kept apart in `tests::words` above.
    fn real_words() -> AskProtected {
        crate::acts::beside().asks.protected
    }

    /// The question the engine asked of work 11's own change under the protected paths, rendered from the real
    /// words and this real content (the four files of the change, each with the reason its return gave and its
    /// diff against main, read from the live engine's record of the work), compared whole with the text kept in
    /// `../tests/fixtures/protected-question.txt`, whose counts of words were made apart from this code.
    #[test]
    fn the_question_of_a_real_change_renders_as_the_text_kept_beside_the_tests() {
        let files: Vec<(&str, &str, &str)> = vec![
            (
                "design/principles/flow.md",
                r#"原则 `the-flow-gives-the-trees-rules` 里"规则是数据，和 guide 一样"已与代码不符，且 guide 不再是数据，改为"在每个会话的 system prompt 里给"；你在问题 `principle_wording` 里选了同意。"#,
                r#"diff --git a/design/principles/flow.md b/design/principles/flow.md
index fdf38c577..efdd261eb 100644
--- a/design/principles/flow.md
+++ b/design/principles/flow.md
@@ -108,9 +108,9 @@ Why: A rule in the project's own guide, left to the engineer and the review to k
 missed it, the change merged (Article 7). The paths are a project's and not the flow's (Article 1).
 
 ### principle the-flow-gives-the-trees-rules
-The rules of the design tree, the tree's own file of rules, are data the cell of every agent takes, as the project's
-guide is (the design of data and context): the flow gives them, and no cell is left to find them by following the
-guide. The guide points to them as well, for the agents that work outside the flow.
+The rules of the design tree, the tree's own file of rules, are given to every agent by the flow, in the system prompt
+of every session, as the project's guide is: no cell is left to find them by following the guide. The guide points to
+them as well, for the agents that work outside the flow.
 Why: Every project's agents need the same rules, and said once in the flow they reach every cell, where a rule an
 agent must find by itself may go unread. An agent outside the flow is given nothing by the flow and has only the
 guide."#,
            ),
            (
                "flow/agents/session.toml",
                r#"system prompt 的第一个 part 由 `datum = "guide"` 改为 `project = "guide"`，AGENTS.md 仍排在最前，从该 work 的 worktree 读，并去掉不再有的 `datum` 这种 part 的说明。"#,
                r#"diff --git a/flow/agents/session.toml b/flow/agents/session.toml
index 590af4a69..7ef79d5b8 100644
--- a/flow/agents/session.toml
+++ b/flow/agents/session.toml
@@ -1,18 +1,16 @@
 # What a line's session begins with: its system prompt, these parts in this order (design statement 24). The program
 # takes it once, as the session begins, and keeps it: a change of a part reaches a session only when it is reopened.
 #
-# A part is one of: `project`, a file of the project that `../project.toml` names; `datum`, the datum of the flow that
-# stands for the file of that name there, as the work's branch has it, in the version current as the session begins,
-# which the session then holds and is given what changed in since (design document `data-and-context`, 24): with no
-# version, no prompt is made, and a flow of agents' cells without the datum is refused as the engine starts;
-# `line = "rules"`, the sets of rules the line takes (`rules/`), in the order its file names them; `words`, a text of
-# the engine's in this directory, its place `{your_line}` filled from `your_line.toml`; `returns = "how_you_return"`,
-# how a cell returns, made from `return/` (`[how_you_return]` in `return.toml`) for the tools the flow names, the place
-# `{store}` in the words of `query` filled with what the engine's records hold. The engine gives each setting these
-# texts name, but for a file of the project, its value beside its name: the project's in its `project.toml`, and the
-# installation's that `installation.toml` names.
+# A part is one of: `project`, a file of the project that `../project.toml` names, read from the work's worktree as the
+# session begins (decision the-projects-files-as-the-work-has-them); `line = "rules"`, the sets of rules the line
+# takes (`rules/`), in the order its file names them; `words`, a text of the engine's in this directory, its place
+# `{your_line}` filled from `your_line.toml`; `returns = "how_you_return"`, how a cell returns, made from `return/`
+# (`[how_you_return]` in `return.toml`) for the tools the flow names, the place `{store}` in the words of `query` filled
+# with what the engine's records hold. The engine gives each setting these texts name, but for a file of the project,
+# its value beside its name: the project's in its `project.toml`, and the installation's that `installation.toml`
+# names.
 parts = [
-  { datum = "guide" },
+  { project = "guide" },
   { project = "constitution" },
   { project = "tree_rules" },
   { line = "rules" },"#,
            ),
            (
                "flow/data/guide.toml",
                r#"删除：`guide` 不再是数据，AGENTS.md 只放在每个会话的 system prompt 里（item #11，background v5）。"#,
                r#"diff --git a/flow/data/guide.toml b/flow/data/guide.toml
deleted file mode 100644
index eeb352e96..000000000
--- a/flow/data/guide.toml
+++ /dev/null
@@ -1,5 +0,0 @@
-# The project's guide for its agents (`[files.guide]` of the project's declaration), as the work's branch has it: data
-# the cell of every agent watches. A session holds the version it began with in its system prompt, and is given what
-# changed since (design document `data-and-context`, 15, 24).
-what = "The project's guide for its agents, as the work's branch has it; between two versions, what changed."
-from = "guide""#,
            ),
            (
                "flow/engineer/flow.toml",
                r#"从 `data` 和 `[every_agent]` 里去掉 `guide`（watches、kinds、do），`[every_agent]` 只剩 `reads` 和 `kinds`；每个代理格子不再关注它，消息里不再出现它。"#,
                r#"diff --git a/flow/engineer/flow.toml b/flow/engineer/flow.toml
index 4a67d05ec..dd504b920 100644
--- a/flow/engineer/flow.toml
+++ b/flow/engineer/flow.toml
@@ -6,7 +6,7 @@ order = ["S1", "R0", "R1", "R2", "D1", "D2", "P1", "P2", "I1", "T1", "T2", "M1",
 # The engine's own data this flow uses, each defined once in `../data/`; a datum each cell or each line has its own of,
 # in `../data/of_a_cell/` or `../data/of_a_line/`, is used where a cell names it. The flow's own data are in `blocks/`,
 # its lines in `lines/`, its named tests in `tests/` and its cells in `cells/`, one file each.
-data = ["start", "background", "dependencies", "asked", "tree", "head", "main", "guide"]
+data = ["start", "background", "dependencies", "asked", "tree", "head", "main"]
 
 # What the item's card shows the owner of the work, in this order: the page shows what this names, and names no datum
 # of its own.
@@ -21,23 +21,16 @@ engine_asks_in = "I1"
 # return holds them, the same for every line of the flow (`../agents/return/return.toml`).
 tools = ["query", "run_tests"]
 
-# What every agent cell of the flow watches and reads beside what its own file names, given first: the project's
-# guide, and every cell's questions and every cell's words, so that what was asked, answered and said is known to the
-# whole work (design document `data-and-context`, 15, 24, 33, 35). `{each}_` names each cell's own datum.
+# What every agent cell of the flow reads beside what its own file names, given first: every cell's questions and every
+# cell's words, so that what was asked, answered and said is known to the whole work (design document
+# `data-and-context`, 15, 33, 35). `{each}_` names each cell's own datum.
 [every_agent]
-watches = ["guide"]
 reads = ["{each}_questions", "{each}_words"]
 
 [every_agent.kinds]
-guide = "last_and_latest"
 "{each}_questions" = "all"
 "{each}_words" = "all"
 
-# What a cell does when the guide is new to it: at its first round, where its session holds the guide from its start,
-# and once the guide changed (design document `data-and-context`, 22).
-[every_agent.do]
-guide = """Work under it as it now stands. Where it changed since the version you last worked from, look over what you hand in for what the change touches and bring that up to date; where the change touches nothing, hand in nothing new for it."""
-
 # The blocks of the plan and of the change, each watched or read as one: a new version of any of them is new to a cell
 # that watches the group, and its round deals with the group by its name (design document `data-and-context`, 12).
 [groups]"#,
            ),
        ];
        let change = Change {
            files: (files.iter())
                .map(|(path, _, diff)| File::of(path, ("1", "2"), diff.as_bytes()).expect("it is told"))
                .collect(),
        };
        let given: BTreeMap<String, String> = (files.iter())
            .map(|(path, why, _)| (path.to_string(), why.to_string()))
            .collect();
        let Some(Question::Asked { ask, .. }) = asking(&Work::default(), &real_words(), &change, &given) else {
            panic!("the change is asked");
        };
        let expected = include_str!("../tests/fixtures/protected-question.txt");
        assert_eq!(ask, expected);
    }
}
