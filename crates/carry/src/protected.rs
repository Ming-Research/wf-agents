//! The paths the project protects (`[protected]` of its declaration), as a work's change touches them (principle
//! `protected-files-are-the-owners`): the work says why each such change is needed, or takes it back, and the change
//! waits at the merge for the owner's yes.
//!
//! The work's own change under those paths is what its branch's head holds there that main, where the branch left it,
//! does not: each file it adds, changes or deletes. Each file's change is told apart by its path and by what the file's
//! own diff adds and takes out, with the lines around them and which of the places that hold the same lines it is at,
//! and not the numbers of the lines ([`identity`]), so that main moving on, and the work taking main in, ask nothing
//! again where the work's own change to the file is the same.
//! The engine asks the owner of it by itself, in the question of `agents/asks.toml` (`[protected]`), which shows each
//! file the owner has not let merge with why the work says it is needed and its change, and recommends the option
//! `merges` names, which lets the change merge: asked again under its name where a file of it is another change, or
//! where the work gives another reason for it while the question stands unanswered, withdrawn once the work touches no
//! such file. The owner's yes holds for each file as its change was when it was asked, in whichever version of the
//! question, and whatever reason is given for it after; a file changed again is asked anew, the others not. The
//! question is the engine's, beside what the round returns, and no agent writes it.
//!
//! Why a file is changed is the work's, said in the field `protected_changes` of a return that does the cell's work,
//! under the file's path, and it stands for the file as it then is: the question asked carries it, and a later version
//! asks with it again while the file is as it was. As a round of a line that may change the work ends, a file of the
//! change that neither its return nor the question that stands says why of, and that the owner did not let merge as it
//! is, is unexplained: its return is sent back for it, where it does the cell's work, and nothing is asked until no file
//! is, so that the owner is asked once, with the reasons.
//!
//! The guarantee is at the merge: the check before it looks at the change of the exact head it checks, and does not
//! pass while a file of that change is not one the owner let merge, by the option `merges` names; it asks, or asks
//! again, where the question does not stand unanswered for the files not let merge, with the reasons the question that
//! stands says and a file no round explained said to have none. A look the check cannot make fails the check. As a round of
//! a line that may change the work ends, the engine looks as well, so that the owner is asked early; that question does
//! not hold the work, which goes on to its reviews by the option it recommends until the owner answers, and the check
//! waits while it stands unanswered (`asked`). A look that fails there asks nothing and sends nothing back, the check
//! being what holds the merge. Where the check itself asks, the question holds the work, as nothing else would bring
//! the owner's answer before the merge.
//!
//! Git is run with no program the repository's configuration or attributes could name, and so that what attributes
//! say of a file cannot keep its content out of the change shown: the configuration is refused first as the acts
//! refuse it, and the diff is given as text, with no external diff and no conversion. Each path git gives is taken as
//! it is, never as a pattern.

use std::collections::{BTreeMap, BTreeSet};

use decide::questions::questions;
use flow::agents::{AskProtected, fill};
use work::{Question, Way, Work};

use crate::git::{self, Place};
use crate::settings::Project;

/// The options every diff of the look is given: no program the configuration names, no conversion an attribute names,
/// and every file shown as text.
const SAFE_DIFF: [&str; 4] = ["--no-ext-diff", "--no-textconv", "--text", "--no-renames"];

/// The lines of context a file's diff is given, and no setting of the repository's changes them: the diff is both what
/// the owner is shown and what tells the file's change apart from another ([`identity`]).
const CONTEXT: [&str; 2] = ["-U3", "--inter-hunk-context=0"];

/// A file of the work's own change under the protected paths.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct File {
    pub(crate) path: String,
    /// What tells its change apart from another change to the file ([`identity`]).
    pub(crate) id: String,
    /// Its change, as text.
    pub(crate) diff: String,
}

impl File {
    /// The file's change told apart from any other: its path and the identity of its change.
    fn line(&self) -> String {
        format!("{} {}", self.path, self.id)
    }
}

/// What tells a file's change apart from another, the digest of its diff (as [`change`] gives it, with the lines of
/// context [`CONTEXT`] names) and of what the file held before it (`before`), without what moves while the change
/// stays the same: the line numbers and the heading of the section a hunk begins in, the names of the commits' blobs,
/// and the paths. What stays is the mode's change and each line the change adds or takes out, with the lines around it,
/// so that the same lines added in another place of the file, where the file means something else, are another change;
/// and, for each hunk, how many places of the file before it hold the same lines it begins at (the lines it takes out
/// and the lines around it), so that the same lines added in another of two places with the same lines around them are
/// another change as well. Main's own changes to the file, away from the lines of the change, leave it as it was. What
/// it costs: main editing within the lines around the change makes the file another change, which is asked again; and
/// so does main adding, before the change, another place that holds the same lines as the place the change is at.
fn identity(diff: &str, before: &str) -> Result<String, String> {
    const MODES: [&str; 4] = ["new file mode ", "deleted file mode ", "old mode ", "new mode "];
    // Split at the line feed alone: a carriage return ending a line is part of it, as git's diff keeps it.
    let base: Vec<&str> = before.split_terminator('\n').collect();
    let mut kept = String::new();
    let mut hunk: Option<Hunk> = None;
    for line in diff.split_terminator('\n') {
        // Every line of a hunk begins with a space, `+`, `-` or `\`: one that begins `@@` is a hunk's own heading.
        if line.starts_with("@@") {
            if let Some(hunk) = hunk.take() {
                hunk.end(&base, &mut kept);
            }
            hunk = Some(Hunk::begin(line)?);
        } else if let Some(hunk) = hunk.as_mut() {
            hunk.read(line);
        } else if MODES.iter().any(|mode| line.starts_with(mode)) {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    if let Some(hunk) = hunk {
        hunk.end(&base, &mut kept);
    }
    Ok(work::digest(&kept))
}

/// A hunk of a file's diff, as [`identity`] reads it.
struct Hunk<'a> {
    /// Where the lines it takes out and the lines around them begin in the file, counted from 0.
    at: usize,
    /// Those lines, as the diff gives them.
    old: Vec<&'a str>,
    /// What the hunk adds, takes out and has around them, as the diff gives it, a line feed ending each line.
    text: String,
}

impl<'a> Hunk<'a> {
    /// The hunk a heading of the form `@@ -<start>[,<count>] +<start>[,<count>] @@ <section>` begins.
    fn begin(heading: &str) -> Result<Hunk<'a>, String> {
        let start = (heading.strip_prefix("@@ -"))
            .and_then(|rest| rest.split([' ', ',']).next())
            .and_then(|start| start.parse::<usize>().ok())
            .ok_or_else(|| format!("a hunk of a diff begins with `{heading}`, which is not a hunk's heading"))?;
        Ok(Hunk {
            at: start.saturating_sub(1),
            old: Vec::new(),
            text: String::new(),
        })
    }

    fn read(&mut self, line: &'a str) {
        if let Some(old) = line.strip_prefix([' ', '-']) {
            self.old.push(old);
        }
        self.text.push_str(line);
        self.text.push('\n');
    }

    /// Puts the hunk in the identity: its lines, after how many places of the file before it hold the lines it begins
    /// at (the file's lines `base`).
    fn end(self, base: &[&str], kept: &mut String) {
        let len = self.old.len();
        let before = if len == 0 {
            0
        } else {
            (0..self.at.min(base.len()))
                .filter(|&place| base.get(place..place + len) == Some(self.old.as_slice()))
                .count()
        };
        kept.push_str(&format!("@@ {before}\n{}", self.text));
    }
}

/// The work's own change under the protected paths, between where it left main and its head.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// Each file it touches, in the order git gives them.
    pub(crate) files: Vec<File>,
}

impl Change {
    /// The change told apart from any other: each file's path and the identity of its change, one to a line, in order.
    pub(crate) fn key(&self) -> String {
        let lines: Vec<String> = self.files.iter().map(File::line).collect();
        lines.join("\n")
    }
}

/// The change under the paths between `base` and `head`, as the work's worktree holds the repository; empty where the
/// project protects no path. The configuration that could make git run a program is refused first.
pub(crate) async fn change(
    project: &Project,
    place: &Place,
    base: &str,
    head: &str,
    paths: &[String],
) -> Result<Change, String> {
    if paths.is_empty() {
        return Ok(Change::default());
    }
    git::configuration(project, place).await?;
    let mut args: Vec<&str> = vec!["diff"];
    args.extend(SAFE_DIFF);
    args.extend(["--raw", "-z", "--no-abbrev", base, head, "--"]);
    args.extend(paths.iter().map(String::as_str));
    let raw = git::git(&place.dir, &args).await?;
    // `:<mode> <mode> <blob> <blob> <status>` and the path, each ended by a NUL.
    let mut parts = raw.split('\0');
    let mut files = Vec::new();
    while let (Some(fields), Some(path)) = (parts.next(), parts.next()) {
        let fields: Vec<&str> = fields.split_whitespace().collect();
        if fields.get(3).is_none() {
            continue;
        }
        let literal = format!(":(literal){path}");
        let mut args: Vec<&str> = vec!["diff"];
        args.extend(SAFE_DIFF);
        args.extend(CONTEXT);
        args.extend([base, head, "--", literal.as_str()]);
        // Whole, as git wrote it: what ends the last line of the change tells it apart too.
        let whole = git::git_whole(&place.dir, &args).await?;
        // What the file held at `base`, to count the places of it that hold the lines a hunk begins at. A file that
        // is new, and a submodule, hold no lines of text.
        let (mode, blob) = (fields[0], fields[2]);
        let before = if blob.bytes().all(|byte| byte == b'0') || mode == ":160000" {
            String::new()
        } else {
            git::git_whole(&place.dir, &["cat-file", "blob", blob]).await?
        };
        files.push(File {
            path: path.to_string(),
            id: identity(&whole, &before)?,
            diff: whole.trim_end().to_string(),
        });
    }
    Ok(Change { files })
}

/// The work's own change under the protected paths at this commit, against where it left main as `main` holds it.
pub(crate) async fn change_at(
    project: &Project,
    place: &Place,
    main: &str,
    head: &str,
    paths: &[String],
) -> Result<Change, String> {
    if paths.is_empty() {
        return Ok(Change::default());
    }
    let base = git::git(&place.dir, &["merge-base", main, head]).await?;
    change(project, place, &base, head, paths).await
}

/// The engine's question of the change as it stands in the work: whether it stands, the files its latest version is
/// of, why that version says each file is changed, the option that version was answered with, and each file's change
/// the owner let merge, by any version of the question.
struct Standing {
    stands: bool,
    about: Option<String>,
    reasons: BTreeMap<String, String>,
    answer: Option<u64>,
    /// The line ([`File::line`]) of each file's change of a version of the question, of any date, whose last answer is
    /// the option `merges` names.
    let_merge: BTreeSet<String>,
}

fn standing(work: &Work, words: &AskProtected) -> Option<Standing> {
    let all = questions(&work.records);
    let q = all.get(words.name.as_str()).filter(|q| q.latest.engine)?;
    let (about, reasons) = match work.question(q.latest) {
        Some(Question::Asked { about, reasons, .. }) => (about.clone(), reasons.clone()),
        _ => (None, BTreeMap::new()),
    };
    let records = &work.records;
    let mut let_merge = BTreeSet::new();
    for version in (records.questions.iter()).filter(|q| q.engine && q.name == words.name) {
        // The owner's last answer to a version is the one that stands: a yes that a later answer takes back lets
        // nothing merge.
        let last = (records.answers.iter())
            .filter(|a| a.question == words.name && a.version == version.at)
            .max_by_key(|a| a.at);
        if last.is_some_and(|a| a.option == words.merges)
            && let Some(Question::Asked { about: Some(about), .. }) = work.question(version)
        {
            let_merge.extend(about.lines().map(str::to_string));
        }
    }
    Some(Standing {
        stands: q.stands(),
        about,
        reasons,
        answer: q.answer.map(|a| a.option),
        let_merge,
    })
}

impl Standing {
    /// Whether it stands of the file as it is: its latest version is of the file with the change it now has.
    fn of(&self, file: &File) -> bool {
        let line = file.line();
        self.stands && (self.about.as_deref()).is_some_and(|about| about.lines().any(|l| l == line))
    }
}

/// The files of the change the owner did not let merge as they are: what is still to be asked, and to say why of.
fn unapproved(standing: Option<&Standing>, change: &Change) -> Change {
    let files = (change.files.iter())
        .filter(|file| !standing.is_some_and(|s| s.let_merge.contains(&file.line())))
        .cloned()
        .collect();
    Change { files }
}

/// Why the work changes each file of the change, by its path: as `given` says it, a return's `protected_changes`,
/// where it says it; else as the question that stands says it of the file as it is. A file of which neither says, or
/// says nothing but whitespace, has none.
fn reasons(standing: Option<&Standing>, change: &Change, given: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    let said = |why: &&String| !why.trim().is_empty();
    let mut reasons = BTreeMap::new();
    for file in &change.files {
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

/// The path of each file of the change that has no reason ([`reasons`]), in the change's order: what the work is still
/// to say why of. `change` is the files the owner did not let merge ([`unapproved`]), the others needing no reason.
fn unexplained(change: &Change, reasons: &BTreeMap<String, String>) -> Vec<String> {
    (change.files.iter())
        .filter(|file| !reasons.contains_key(&file.path))
        .map(|file| file.path.clone())
        .collect()
}

/// The path of each file of the change that the owner did not let merge as it is, in the change's order, whichever
/// version of the question he answered with the option `merges` names for it: what the check before the merge holds
/// the work for. Empty where the owner let all of it merge, and where the change is empty.
pub(crate) fn held_back(work: &Work, words: &AskProtected, change: &Change) -> Vec<String> {
    let standing = standing(work, words);
    (unapproved(standing.as_ref(), change).files.into_iter())
        .map(|file| file.path)
        .collect()
}

/// What the engine asks of the change, where it is to ask anything, of each file the owner did not let merge as it is,
/// with why the work changes it as `given` or the question that stands says it ([`reasons`]): the question asked, or
/// asked anew where the one that stands is of other files or changes, or says other reasons and is not answered, or
/// was answered with another option than the one that lets it merge; or withdrawn where the work's change is empty and
/// one stands, or where it stands unanswered and the owner let all of the change merge. None where the question stands
/// unanswered of these files with these reasons, or where nothing is left to ask, whatever reasons are given for a
/// file the owner let merge.
pub(crate) fn asking(
    work: &Work,
    words: &AskProtected,
    change: &Change,
    given: &BTreeMap<String, String>,
) -> Option<Question> {
    let standing = standing(work, words);
    asked(standing.as_ref(), words, change, given, true)
}

fn asked(
    standing: Option<&Standing>,
    words: &AskProtected,
    whole: &Change,
    given: &BTreeMap<String, String>,
    waits: bool,
) -> Option<Question> {
    let change = &unapproved(standing, whole);
    if change.files.is_empty() {
        // A question that stands answered, of a change the owner let merge, stays as his answer to it.
        let nothing_left = standing.filter(|s| s.stands && (whole.files.is_empty() || s.answer.is_none()));
        return nothing_left.map(|_| Question::Withdrawn {
            name: words.name.clone(),
            why: words.withdrawn.clone(),
        });
    }
    let reasons = reasons(standing, change, given);
    let key = change.key();
    let of_it = standing.filter(|s| s.stands && s.about.as_deref() == Some(key.as_str()));
    let stays = of_it.is_some_and(|s| s.answer.is_none() && s.reasons == reasons);
    if stays {
        return None;
    }
    let files: Vec<String> = (change.files.iter())
        .map(|file| {
            let why = reasons.get(&file.path).unwrap_or(&words.no_reason);
            let places = [("path", &file.path), ("why", why), ("diff", &file.diff)];
            fill(&words.file, &places.map(|(name, value)| (name, value.as_str())))
        })
        .collect();
    let ask = fill(&words.ask, &[("files", &files.join("\n\n"))]);
    Some(Question::Asked {
        name: words.name.clone(),
        waits,
        // The engine's question settles no choice of the design tree's: it is not marked.
        tree: None,
        recommends: Some(words.merges),
        ask,
        options: (words.options.iter())
            .map(|o| Way {
                does: o.does.clone(),
                follows: o.follows.clone(),
            })
            .collect(),
        about: Some(key),
        reasons,
    })
}

/// What the engine finds of the work's change under the protected paths as a round ends.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// What it asks the owner, where it asks anything.
    pub(crate) asks: Option<Question>,
    /// The path of each file of the change of which neither the return nor the question that stands says why, and that
    /// the owner did not let merge as it is, where the return does the cell's work, which is sent back for them.
    pub(crate) unexplained: Vec<String>,
}

/// What the engine finds of the work's change under the protected paths at the head of its branch as a round ends,
/// the round's return saying why the work changes each file where it does the cell's work (`given`), none where it
/// only asks for calls: the early notice of what the check before the merge holds the work to. Where a file of the
/// change is unexplained ([`unexplained`]), nothing is asked, and a return that does the cell's work is sent back for
/// each such file; one that asks for calls cannot say why, and the round of its run that does the cell's work is held
/// to it.
pub(crate) async fn look(
    project: &Project,
    place: &Place,
    main: &str,
    paths: &[String],
    words: &AskProtected,
    work: &Work,
    given: Option<&BTreeMap<String, String>>,
) -> Result<Looked, String> {
    let change = change_at(project, place, main, &place.reference(), paths).await?;
    let none = BTreeMap::new();
    let said = given.unwrap_or(&none);
    let standing = standing(work, words);
    let rest = unapproved(standing.as_ref(), &change);
    let reasons = reasons(standing.as_ref(), &rest, said);
    let unexplained = unexplained(&rest, &reasons);
    if !unexplained.is_empty() {
        let unexplained = if given.is_some() { unexplained } else { Vec::new() };
        return Ok(Looked {
            asks: None,
            unexplained,
        });
    }
    Ok(Looked {
        asks: asked(standing.as_ref(), words, &change, said, false),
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

    /// The paths the tests' project protects.
    fn paths() -> Vec<String> {
        vec!["AGENTS.md".to_string(), "flow/".to_string()]
    }

    /// The question's words, as the flow crate's tests write them.
    fn words() -> AskProtected {
        crate::returns::tests::words().asks.protected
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
        look(&repo.project, place, "main", &paths(), &words(), work, given).await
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
        let run = RunId(1);
        let mut work = Work::default();
        work.records.started.push(Started {
            run,
            cell: "build".into(),
            at: Seq(1),
            because: Vec::new(),
            basis: Default::default(),
        });
        work.records.returned.push(Returned { run, at: Seq(2) });
        let withdrawn = matches!(question, Question::Withdrawn { .. });
        work.records.questions.push(Questioned {
            name: question.name().to_string(),
            cell: "build".into(),
            run,
            engine: true,
            waits: !withdrawn,
            withdrawn,
            at: Seq(3),
        });
        if let Some(option) = answer {
            work.records.answers.push(Answered {
                question: question.name().to_string(),
                version: Seq(3),
                option,
                why: None,
                at: Seq(4),
            });
        }
        let back = Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: vec![question],
            waits_for: None,
            read: Vec::new(),
            protected: Default::default(),
        };
        work.back.insert((run, 1), back);
        work
    }

    /// The work with a later version of the engine's question, its own run's round ended with it, answered with this
    /// option where one is given: the owner's answers to the earlier versions stand.
    fn asked_after(mut work: Work, question: Question, answer: Option<u64>) -> Work {
        let n = work.records.started.len() as u64 + 1;
        let (run, base) = (RunId(n), 10 * n);
        work.records.started.push(Started {
            run,
            cell: "build".into(),
            at: Seq(base + 1),
            because: Vec::new(),
            basis: Default::default(),
        });
        work.records.returned.push(Returned { run, at: Seq(base + 2) });
        let withdrawn = matches!(question, Question::Withdrawn { .. });
        work.records.questions.push(Questioned {
            name: question.name().to_string(),
            cell: "build".into(),
            run,
            engine: true,
            waits: !withdrawn,
            withdrawn,
            at: Seq(base + 3),
        });
        if let Some(option) = answer {
            work.records.answers.push(Answered {
                question: question.name().to_string(),
                version: Seq(base + 3),
                option,
                why: None,
                at: Seq(base + 4),
            });
        }
        let back = Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: vec![question],
            waits_for: None,
            read: Vec::new(),
            protected: Default::default(),
        };
        work.back.insert((run, 1), back);
        work
    }

    /// A started work whose main holds this guide, its own place.
    async fn started_on(guide: &str) -> (Repo, Place) {
        let repo = Repo::new("true");
        commits(&repo.project.repo, "AGENTS.md", guide);
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main")
            .await
            .unwrap();
        (repo, started.place)
    }

    /// A guide of twenty lines, `rule 01` to `rule 20`.
    fn guide() -> String {
        (1..=20).map(|n| format!("rule {n:02}\n")).collect()
    }

    /// The change under the protected paths as the work's branch has it now.
    async fn change_now(repo: &Repo, place: &Place) -> Change {
        change_at(&repo.project, place, "main", &place.reference(), &paths())
            .await
            .unwrap()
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
            tree,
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
        assert_eq!(tree, None, "the engine's question is not marked `tree`");
        assert_eq!(
            recommends,
            Some(words().merges),
            "it recommends letting the change merge"
        );
        // Each file, with its reason in the work's words, and then its own change.
        let (guide, cell) = (
            ask.find("- AGENTS.md. Why: The guide must say it.\n").expect(&ask),
            ask.find("- flow/cell.toml. Why: The flow needs the cell.\n")
                .expect(&ask),
        );
        assert!(ask.starts_with("May this merge?\n\n- AGENTS.md. "), "{ask}");
        let (rules, title) = (
            ask.find("+Rules.").expect(&ask),
            ask.find("+title = \"A cell\"").expect(&ask),
        );
        assert!(guide < rules && rules < cell && cell < title, "{ask}");
        assert!(!ask.contains("greeting.txt"), "only what is protected is shown: {ask}");
        assert_eq!(options.len(), 2);
        assert_eq!(reasons, every_reason(), "the question keeps why of each file");
        let about = about.expect("the question says what change it is of");
        let files: Vec<&str> = about.lines().map(|line| line.split(' ').next().unwrap()).collect();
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
        assert!(ask.contains("Why: The rules changed again.\n"), "{ask}");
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
        assert!(
            matches!(&question, Question::Asked { ask, .. } if ask.contains("Why: The guide must say it, and why."))
        );
        let head = place.reference();
        let change = change_at(&repo.project, &place, "main", &head, &paths()).await.unwrap();
        assert!(
            !held_back(&asked_with(question, None), &words(), &change).is_empty(),
            "asked anew, it stands unanswered"
        );
        let let_it = asked_with(asked, Some(words().merges));
        assert_eq!(found(&repo, &place, &let_it, Some(&other)).await, Ok(Looked::default()));
        assert!(held_back(&let_it, &words(), &change).is_empty());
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
        let change = change_at(&repo.project, &place, "main", &head, &paths()).await.unwrap();
        let Some(Question::Asked { ask, reasons, .. }) = asking(&Work::default(), &words(), &change, &BTreeMap::new())
        else {
            panic!("nothing is asked");
        };
        assert!(ask.contains("- AGENTS.md. Why: none.\ndiff --git"), "{ask}");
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
        assert!(ask.contains("- AGENTS.md. Why: The guide must say it.\n"), "{ask}");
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
        let change = change_at(&repo.project, &place, "main", &head, &paths()).await.unwrap();
        let files: Vec<&str> = change.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(files, ["flow/cell.toml"], "main's own change is not the work's");
    }

    // Work 568 was asked its protected files four times, each time every file of the change: main had changed a file
    // the work changed too, so the content the file ended with was another, though the work's own change was not.
    #[tokio::test]
    async fn main_editing_the_same_file_away_from_the_works_change_asks_nothing_again() {
        let (repo, place) = started_on(&guide()).await;
        commits(
            &place.dir,
            "AGENTS.md",
            &guide().replacen("rule 02\n", "rule 02\nmine\n", 1),
        );
        let before = change_now(&repo, &place).await;
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(asked, Some(words().merges));
        // Main edits the other end of the file, and the work takes main in.
        commits(
            &repo.project.repo,
            "AGENTS.md",
            &guide().replacen("rule 20\n", "rule 20, edited\n", 1),
        );
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let after = change_now(&repo, &place).await;
        assert_eq!(after.key(), before.key(), "the work's own change is the same");
        assert!(held_back(&work, &words(), &after).is_empty());
        assert_eq!(asking(&work, &words(), &after, &BTreeMap::new()), None);
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        let none = found(&repo, &place, &work, Some(&BTreeMap::new())).await;
        assert_eq!(none, Ok(Looked::default()), "nothing is asked, nothing is unexplained");
    }

    #[tokio::test]
    async fn a_line_next_to_the_works_change_that_main_edits_asks_the_file_again() {
        let (repo, place) = started_on(&guide()).await;
        commits(
            &place.dir,
            "AGENTS.md",
            &guide().replacen("rule 02\n", "rule 02\nmine\n", 1),
        );
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(asked, Some(words().merges));
        // The line two below the work's, which its diff shows as context.
        commits(
            &repo.project.repo,
            "AGENTS.md",
            &guide().replacen("rule 04\n", "rule 04, edited\n", 1),
        );
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let change = change_now(&repo, &place).await;
        assert_eq!(held_back(&work, &words(), &change), ["AGENTS.md"]);
        assert!(matches!(
            looked(&repo, &place, &work).await,
            Ok(Some(Question::Asked { .. }))
        ));
    }

    #[tokio::test]
    async fn the_same_line_added_in_another_place_of_a_file_is_another_change() {
        let (repo, place) = started_on(&guide()).await;
        commits(
            &place.dir,
            "AGENTS.md",
            &guide().replacen("rule 02\n", "rule 02\nmine\n", 1),
        );
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(asked, Some(words().merges));
        let before = change_now(&repo, &place).await;
        assert!(held_back(&work, &words(), &before).is_empty());
        commits(
            &place.dir,
            "AGENTS.md",
            &guide().replacen("rule 15\n", "rule 15\nmine\n", 1),
        );
        let moved = change_now(&repo, &place).await;
        assert_ne!(moved.key(), before.key());
        assert_eq!(
            held_back(&work, &words(), &moved),
            ["AGENTS.md"],
            "moved, the line means something else"
        );
    }

    // Two places of a workflow that read the same, a job and its copy: the owner's yes to a line added in the one is
    // no yes to the same line added in the other.
    #[tokio::test]
    async fn the_same_line_added_in_the_other_of_two_places_that_read_the_same_is_another_change() {
        let section = "a\nb\nc\nd\ne\nf\ng\n";
        let (repo, place) = started_on(&format!("{section}{section}")).await;
        let with_mine = section.replacen("d\n", "d\nmine\n", 1);
        commits(&place.dir, "AGENTS.md", &format!("{with_mine}{section}"));
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(asked, Some(words().merges));
        let first = change_now(&repo, &place).await;
        assert!(held_back(&work, &words(), &first).is_empty());
        commits(&place.dir, "AGENTS.md", &format!("{section}{with_mine}"));
        let second = change_now(&repo, &place).await;
        assert_ne!(second.key(), first.key());
        assert_eq!(
            held_back(&work, &words(), &second),
            ["AGENTS.md"],
            "the line added in the other place is not the one the owner let merge"
        );
    }

    // What main adds is counted against the file the work's change is made to: a place that reads the same, which main
    // makes before the work's change, is another change of the file, one it makes after is not.
    #[tokio::test]
    async fn main_making_a_place_that_reads_the_same_asks_the_file_again_where_it_comes_before_the_change_only() {
        let start = "top\nq1\nq2\nq3\nq4\nq5\nq6\nbetween\na\nb\nc\nd\ne\nf\ng\nbottom\nr1\nr2\nr3\nr4\nr5\nr6\n";
        let same = "b\nc\nd\ne\nf\ng\n";
        for (replaced, asked_again) in [("q1\nq2\nq3\nq4\nq5\nq6\n", true), ("r1\nr2\nr3\nr4\nr5\nr6\n", false)] {
            let (repo, place) = started_on(start).await;
            commits(&place.dir, "AGENTS.md", &start.replacen("d\n", "d\nmine\n", 1));
            let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
            let work = asked_with(asked, Some(words().merges));
            commits(&repo.project.repo, "AGENTS.md", &start.replacen(replaced, same, 1));
            run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
            let change = change_now(&repo, &place).await;
            assert_eq!(
                held_back(&work, &words(), &change).is_empty(),
                !asked_again,
                "main makes a place that reads the same by changing {replaced:?}"
            );
        }
    }

    #[tokio::test]
    async fn only_the_file_changed_after_the_owner_let_the_change_merge_is_asked_again() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let first = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(first, Some(words().merges));
        commits(&place.dir, "flow/cell.toml", "title = \"Another cell\"\n");
        // The guide needs no reason any more: the owner let it merge.
        let said = because(&[("flow/cell.toml", "The cell is another.")]);
        let again = found(&repo, &place, &work, Some(&said)).await.unwrap();
        assert_eq!(again.unexplained, Vec::<String>::new());
        let Some(question @ Question::Asked { .. }) = again.asks else {
            panic!("the file changed again is not asked: {again:?}");
        };
        let Question::Asked {
            ask, about, reasons, ..
        } = &question
        else {
            unreachable!()
        };
        assert!(ask.contains("- flow/cell.toml. Why: The cell is another.\n"), "{ask}");
        assert!(ask.contains("+title = \"Another cell\""), "{ask}");
        assert!(!ask.contains("AGENTS.md") && !ask.contains("+Rules."), "{ask}");
        assert_eq!(reasons, &said);
        let files: Vec<&str> = (about.as_deref().unwrap().lines())
            .map(|line| line.split(' ').next().unwrap())
            .collect();
        assert_eq!(files, ["flow/cell.toml"]);
        let change = change_now(&repo, &place).await;
        let waiting = asked_after(work.clone(), question.clone(), None);
        assert_eq!(held_back(&waiting, &words(), &change), ["flow/cell.toml"]);
        assert_eq!(asking(&waiting, &words(), &change, &said), None, "it stands unanswered");
        let let_it = asked_after(work, question, Some(words().merges));
        assert!(held_back(&let_it, &words(), &change).is_empty());
    }

    #[tokio::test]
    async fn a_change_that_moved_away_and_came_back_is_not_asked_again() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(asked, Some(words().merges));
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        assert_eq!(
            held_back(&work, &words(), &change_now(&repo, &place).await),
            ["AGENTS.md"]
        );
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        assert!(held_back(&work, &words(), &change_now(&repo, &place).await).is_empty());
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        // Taken back whole in between, the question is withdrawn and the owner's yes to the file is kept.
        run(&place.dir, &["rm", "-q", "AGENTS.md"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the guide back"]);
        let withdrawn = found(&repo, &place, &work, Some(&BTreeMap::new())).await.unwrap().asks;
        let work = asked_after(work, withdrawn.expect("a question that stands is withdrawn"), None);
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
    }

    #[tokio::test]
    async fn a_question_that_stands_unanswered_of_files_all_let_merge_is_withdrawn_and_an_answered_one_stays() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let work = asked_with(first, Some(words().merges));
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let second = looked(&repo, &place, &work).await.unwrap().unwrap();
        run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
        // The guide is still changed and the owner let it merge: nothing is left to ask, and the question goes.
        let waiting = asked_after(work.clone(), second.clone(), None);
        let withdrawn = looked(&repo, &place, &waiting).await;
        assert!(
            matches!(&withdrawn, Ok(Some(Question::Withdrawn { .. }))),
            "{withdrawn:?}"
        );
        // Answered, it is the owner's word, and stays.
        let answered = asked_after(work, second, Some(words().merges));
        assert_eq!(looked(&repo, &place, &answered).await, Ok(None));
    }

    #[tokio::test]
    async fn an_approval_kept_in_the_old_form_of_a_files_content_asks_the_file_once_more() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let Some(Question::Asked {
            name,
            waits,
            tree,
            recommends,
            ask,
            options,
            reasons,
            ..
        }) = looked(&repo, &place, &Work::default()).await.unwrap()
        else {
            panic!("nothing is asked");
        };
        let blob = run(&place.dir, &["rev-parse", "HEAD:AGENTS.md"]);
        let old = Question::Asked {
            name,
            waits,
            tree,
            recommends,
            ask,
            options,
            about: Some(format!("AGENTS.md {blob}")),
            reasons,
        };
        let work = asked_with(old, Some(words().merges));
        let change = change_now(&repo, &place).await;
        assert_eq!(held_back(&work, &words(), &change), ["AGENTS.md"]);
    }

    #[test]
    fn what_tells_a_files_change_apart_is_what_it_adds_and_takes_out_and_where_not_the_numbers_of_the_lines() {
        let diff = |numbers: &str, heading: &str, before: &str, added: &str| {
            format!(
                "diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n@@ {numbers} @@ {heading}\n {before}\n+{added}\n-gone\n z\n"
            )
        };
        let id = |diff: &str| identity(diff, "").unwrap();
        let one = id(&diff("-3,3 +3,3", "# Section", "a", "x"));
        assert_eq!(
            one,
            id(&diff("-40,3 +41,3", "# Another section", "a", "x")),
            "the numbers and the heading of the hunk move without the change"
        );
        assert_ne!(one, id(&diff("-3,3 +3,3", "# Section", "a", "y")), "another line added");
        assert_ne!(one, id(&diff("-3,3 +3,3", "# Section", "b", "x")), "another place");
        // The first line of the hunk's body is not mistaken for a header, and the mode of a new file is told.
        let removes =
            "diff --git a/f b/f\nindex 1111111..2222222 100644\n--- a/f\n+++ b/f\n@@ -1 +1 @@\n--- a comment\n+x\n";
        let other = removes.replace("--- a comment", "--- another comment");
        assert_ne!(id(removes), id(&other));
        let plain = "diff --git a/f b/f\nnew file mode 100644\nindex 0000000..2222222\n--- /dev/null\n+++ b/f\n@@ -0,0 +1 @@\n+x\n";
        let runs = plain.replace("100644", "100755");
        assert_ne!(id(plain), id(&runs), "the mode is part of the change");
        let heading = identity("diff --git a/f b/f\n@@ somewhere @@\n+x\n", "");
        assert!(
            heading.is_err(),
            "a hunk that begins with no line number is refused: {heading:?}"
        );
    }

    #[test]
    fn a_hunk_is_told_apart_by_how_many_places_before_it_hold_the_lines_it_begins_at() {
        // The hunk adds a line to a place of five lines, which the file holds once or more.
        let add = |start: usize| format!("@@ -{start},5 +{start},6 @@\n k\n l\n m\n+mine\n n\n o\n");
        let (place, other) = ("k\nl\nm\nn\no\n", "p\nq\nr\ns\nt\n");
        let id = |diff: &str, file: &str| identity(diff, file).unwrap();
        let alone = id(&add(1), place);
        assert_eq!(
            alone,
            id(&add(6), &format!("{other}{place}")),
            "the only place: where it stands in the file is not part of the change"
        );
        assert_eq!(
            alone,
            id(&add(1), &format!("{place}{other}{place}")),
            "a place after it counts for nothing"
        );
        assert_ne!(
            alone,
            id(&add(6), &format!("{place}{place}")),
            "another place before it: the second of two"
        );
        assert_ne!(
            id(&add(6), &format!("{place}{place}")),
            id(&add(11), &format!("{place}{place}{place}")),
            "the second of two is not the third of three"
        );
        // Each hunk of a diff is counted by itself, the first and the last as well.
        let thrice = format!("{place}{place}{place}");
        let two = |first: usize, second: usize| id(&format!("{}{}", add(first), add(second)), &thrice);
        assert_ne!(
            two(1, 11),
            two(6, 11),
            "the first hunk is the first place in the one and the second in the other"
        );
        assert_ne!(
            two(1, 6),
            two(1, 11),
            "the second hunk is the second place in the one and the third in the other"
        );
    }

    #[tokio::test]
    async fn a_line_that_differs_only_by_a_carriage_return_is_another_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let plain = change_now(&repo, &place).await;
        commits(&place.dir, "AGENTS.md", "Rules.\r\n");
        let with_return = change_now(&repo, &place).await;
        assert_ne!(
            plain.files[0].id, with_return.files[0].id,
            "git's diff says the two lines differ, and in a script or a workflow they do"
        );
    }

    #[tokio::test]
    async fn a_line_that_differs_only_by_white_space_at_its_end_is_another_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let plain = change_now(&repo, &place).await;
        commits(&place.dir, "AGENTS.md", "Rules. \n");
        let spaced = change_now(&repo, &place).await;
        assert_ne!(
            plain.files[0].id, spaced.files[0].id,
            "the last line of a file's change is told apart by what ends it too"
        );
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
    async fn the_owners_last_answer_to_a_version_is_the_one_that_stands() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let change = change_now(&repo, &place).await;
        let (words, none) = (words(), BTreeMap::new());
        let other = if words.merges == 1 { 2 } else { 1 };
        // A second answer to the version `asked_with` gives, which the first answer's record precedes.
        let then = |mut work: Work, option: u64| {
            work.records.answers.push(Answered {
                question: words.name.clone(),
                version: Seq(3),
                option,
                why: None,
                at: Seq(5),
            });
            work
        };
        // A yes that a later answer to the same version takes back lets nothing merge, and the change is asked anew.
        let taken_back = then(asked_with(asked.clone(), Some(words.merges)), other);
        assert_eq!(held_back(&taken_back, &words, &change), ["AGENTS.md"]);
        let anew = asking(&taken_back, &words, &change, &none);
        assert!(matches!(anew, Some(Question::Asked { .. })), "asked anew: {anew:?}");
        // Another option that a later yes follows lets it merge.
        let let_it = then(asked_with(asked, Some(other)), words.merges);
        assert!(held_back(&let_it, &words, &change).is_empty());
        assert_eq!(asking(&let_it, &words, &change, &none), None);
    }

    #[tokio::test]
    async fn only_the_option_that_lets_it_merge_lets_this_very_change_merge_and_any_other_asks_anew() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = looked(&repo, &place, &Work::default()).await.unwrap().unwrap();
        let head = place.reference();
        let change = change_at(&repo.project, &place, "main", &head, &paths()).await.unwrap();
        let (words, none) = (words(), BTreeMap::new());
        let unanswered = asked_with(asked.clone(), None);
        assert_eq!(held_back(&unanswered, &words, &change), ["AGENTS.md"], "not answered");
        assert_eq!(
            asking(&unanswered, &words, &change, &none),
            None,
            "it stands unanswered"
        );
        let let_it = asked_with(asked.clone(), Some(words.merges));
        assert!(held_back(&let_it, &words, &change).is_empty());
        assert_eq!(asking(&let_it, &words, &change, &none), None);
        let other = if words.merges == 1 { 2 } else { 1 };
        let taken_back = asked_with(asked, Some(other));
        assert!(
            !held_back(&taken_back, &words, &change).is_empty(),
            "another option is no yes"
        );
        let anew = asking(&taken_back, &words, &change, &none);
        let key = change.key();
        assert!(
            matches!(&anew, Some(Question::Asked { about, .. }) if about.as_deref() == Some(key.as_str())),
            "the change still there is asked anew: {anew:?}"
        );
        // A yes to this change lets no other merge.
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        let other = change_at(&repo.project, &place, "main", &head, &paths()).await.unwrap();
        assert_eq!(held_back(&let_it, &words, &other), ["AGENTS.md"]);
    }

    #[tokio::test]
    async fn a_project_that_protects_no_path_asks_nothing() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = look(
            &repo.project,
            &place,
            "main",
            &[],
            &words(),
            &Work::default(),
            Some(&BTreeMap::new()),
        )
        .await;
        assert_eq!(asked, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn a_configuration_that_names_a_program_is_refused_before_the_look() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let marked = repo.data.join("external-ran");
        let program = repo.data.join("external");
        marking(&program, &marked);
        run(
            &repo.project.repo,
            &["config", "diff.external", &program.display().to_string()],
        );
        let refused = looked(&repo, &place, &Work::default()).await;
        assert!(
            matches!(&refused, Err(why) if why.contains("diff.external")),
            "{refused:?}"
        );
        assert!(!marked.exists(), "the external diff was run");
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
            ask.find("- flow/a*.toml. Why").expect(&ask),
            ask.find("- flow/ab.toml").expect(&ask),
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
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow");
        flow::agents::read(&root)
            .expect("the words beside the flows of this repository are read")
            .asks
            .protected
    }

    /// The question the engine asked of work 11's own change under the protected paths, rendered from the real
    /// words and this real content (the four files of the change, each with the reason its return gave and its
    /// diff against main, read from the live engine's record of the work), compared whole with the text kept in
    /// `../tests/fixtures/protected-question.txt`.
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
                .map(|(path, _, diff)| File {
                    path: path.to_string(),
                    id: "id".to_string(),
                    diff: diff.to_string(),
                })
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
