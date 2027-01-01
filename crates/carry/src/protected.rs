//! The paths the project protects (`[protected]` of its declaration), as a work's change touches them (principle
//! `protected-files-are-the-owners`): the work says why each such change is needed, or takes it back, and the change
//! waits at the merge for the owner's yes.
//!
//! The work's own change under those paths, and how a file's change is told, are those of [`crate::file_changes`].
//!
//! The owner lets each file's change merge on its own ([`held`]): one he let merge is not shown again, whatever becomes
//! of the other files, until he says of a question that asked about the file that it is to be taken back. A file's
//! change is the one asked about where it is told the same, or, where main has changed the file since, where that change
//! applied to main's file as it is now gives the work's file ([`carry`]), so that the same lines put elsewhere are
//! another change.
//!
//! A change the owner turned down and the work left as it was, with no reason other than those it was asked with then, is
//! not asked again as a round ends ([`look`]): the return of the cell the answer runs is sent back until it takes the
//! change back, changes it or gives a new reason. Asked again, the question says it was turned down before, and why it
//! was asked then. The engine
//! asks him of the files he has not let merge by itself, in the question of `agents/asks.toml` (`[protected]`), which
//! shows each with why the work says it is needed, how many words it adds and removes and its change, and recommends
//! the option `merges` names, which lets them merge: asked again under its name where those files or their changes are
//! others, or where the work gives another reason for one while the question stands unanswered, withdrawn once the work
//! touches none of the paths, or, while it stands unanswered, none but what he let merge or, as a round ends, what he
//! turned down and the work left as it was with no new reason. The owner's yes to a change holds while the change is the
//! same, whatever reason is given for it after. The question is the engine's, beside what the round returns, and no
//! agent writes it.
//!
//! Why a file is changed is the work's, said in the field `protected_changes` of a return of either kind,
//! under the file's path, and it stands for the file as it then is: the question asked carries it, and a later version
//! asks with it again while the file's change is as it was; a return that says nothing of the file takes the reason the
//! latest return of the work gave for its change as it is, committed or as the worktree then held it. As a round of a line that may change the work ends, a file
//! of the change that neither its return nor the question that stands says why of, and that the owner did not let
//! merge, is unexplained: its return is sent back for it, and nothing is asked until no
//! file is, so that the owner is asked once, with the reasons.
//!
//! A file the project declares temporary (`[protected] temporary`) that the work's head holds, added or changed, is
//! never asked about, needs no reason and never merges ([`never_merges`]): the check before the merge fails while there
//! is one. Deleting a temporary file main holds is a change like any other. What a return says of a temporary file is
//! kept as of any other, for the list the reviews are given.
//!
//! A text agents are sent has a ceiling ([`crate::sent_texts`]). Its change waits for the work's review alone, for the
//! same question, or for one of another name that only the owner answers ([`parted`]); what is said here of the question
//! holds of each.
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

use std::collections::BTreeMap;

use decide::Answered;
use decide::questions::questions;
use flow::agents::{AskProtected, fill};
use serde_json::{Value, json};
use work::{Question, Way, Work};

use crate::file_changes::{Change, File, Told, Waits, change};
use crate::git::{self, Place};
use crate::programs::Git;
use crate::refresh::Judging;
use crate::sent_texts::Texts;

/// The words of the engine's questions of protected files: the one asked of any of them, and the one the owner alone
/// answers, of a text agents are sent ([`crate::sent_texts`]).
#[derive(Clone, Copy)]
pub(crate) struct Asked<'a> {
    words: &'a AskProtected,
    texts: Option<&'a Texts>,
}

impl<'a> Asked<'a> {
    pub(crate) fn of(words: &'a AskProtected, texts: &'a Texts) -> Asked<'a> {
        Asked {
            words,
            texts: Some(texts),
        }
    }

    #[cfg(test)]
    pub(crate) fn alone(words: &'a AskProtected) -> Asked<'a> {
        Asked { words, texts: None }
    }

    fn owners(self) -> Option<&'a AskProtected> {
        self.texts.and_then(Texts::question)
    }

    pub(crate) fn all(self) -> Vec<&'a AskProtected> {
        [Some(self.words), self.owners()].into_iter().flatten().collect()
    }
}

/// Fills in each file of the change what its question is to know: its earlier tellings ([`carry`]) and what it waits
/// for ([`Texts::weigh`]). The change is between the last two of `commits`, to merge into the first.
pub(crate) async fn prepare(
    place: &Place,
    work: &Work,
    asked: Asked<'_>,
    commits: (&str, &str, &str),
    change: &mut Change,
) -> Result<(), String> {
    for words in asked.all() {
        carry(place, work, words, change).await?;
    }
    match asked.texts {
        Some(texts) => texts.weigh(&place.dir, commits, &mut change.files).await,
        None => Ok(()),
    }
}

/// The change by the question each file is of: the one asked of any protected file, and the owner's own. A file of
/// neither waits for the work's review alone.
#[derive(Debug, Default)]
pub(crate) struct Parts {
    pub(crate) answered: Change,
    pub(crate) owners: Change,
}

/// Parts the change ([`Parts`]). A file waits for the review alone only where the work says why it changes it, in
/// `given` or before, so that the review is given why, and where no answer turned the change down. A change the owner's
/// own question was answered about stays of that question.
pub(crate) fn parted(work: &Work, asked: Asked<'_>, change: Change, given: &BTreeMap<String, String>) -> Parts {
    let all = Approvals::of(work, &asked.all());
    let owners = asked.owners().map(|words| (words, Approvals::of(work, &[words])));
    let mut parts = Parts::default();
    for file in change.files {
        let down = |words| !turned_down(work, words, &[&file]).is_empty();
        let answered_by_the_owner =
            (owners.as_ref()).is_some_and(|(words, answers)| answers.lets_merge(&file) || down(words));
        let explained = || {
            (given.get(&file.path)).is_some_and(|why| !why.trim().is_empty())
                || crate::reasons::kept_protected(work, &file).is_some()
                || all.why(&file).is_some()
        };
        if matches!(file.waits, Waits::Owner(_)) || answered_by_the_owner {
            parts.owners.files.push(file);
        } else if file.waits == Waits::Answer || !explained() || down(asked.words) {
            parts.answered.files.push(file);
        }
    }
    parts
}

/// What the engine says beside a file of the question, by the file's path: of the project's declaration, that the engine
/// that is running cannot use it as the change leaves it; of a file that waits for the owner's own yes, why. A question
/// that stands without it is asked again.
pub(crate) type Notes = BTreeMap<String, String>;

/// The notes of these files, the change leaving the declaration as `commit` holds it, which `judging` judges.
pub(crate) async fn notes(judging: Option<&Judging>, words: &AskProtected, held: &[&File], commit: &str) -> Notes {
    let mut notes: Notes = (held.iter())
        .filter_map(|file| match &file.waits {
            Waits::Owner(why) => Some((file.path.clone(), why.clone())),
            _ => None,
        })
        .collect();
    let Some(judging) = judging else {
        return notes;
    };
    if held.iter().any(|file| file.path == flow::agents::DECLARATION)
        && let Some(why) = judging.unusable_at(commit).await
    {
        let unusable = fill(&words.declaration_unusable, &[("why", &why)]);
        (notes.entry(flow::agents::DECLARATION.to_string()))
            .and_modify(|note| *note = format!("{note}\n\n{unusable}"))
            .or_insert(unusable);
    }
    notes
}

/// A file's change as a version of the question keeps it.
#[derive(Clone, Debug)]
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
            Kept::Told(told) => *told == file.told || file.carried.contains(told),
            Kept::Ends(content) => *content == file.told.to,
        }
    }
}

/// Whether the file never merges: one the project declares temporary, by these patterns, that the work's head holds.
pub(crate) fn never_merges(temporary: &[String], file: &File) -> bool {
    !file.deleted() && flow::agents::is_temporary(temporary, &file.path)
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
    /// What it asks, with the notes beside its files.
    ask: String,
    answered: bool,
}

fn standing(work: &Work, words: &AskProtected) -> Option<Standing> {
    let all = questions(&work.records);
    let q = all.get(words.name.as_str()).filter(|q| q.latest.engine)?;
    let (of, reasons, ask) = match work.question(q.latest) {
        Some(Question::Asked {
            about, reasons, ask, ..
        }) => (about.as_deref().map(kept), reasons.clone(), ask.clone()),
        _ => (None, BTreeMap::new(), String::new()),
    };
    Some(Standing {
        stands: q.stands(),
        // default: a latest version of the engine's question that is not an ask has no change it is about, so the
        // question does not stay and is asked again.
        of: of.unwrap_or_default(),
        reasons,
        ask,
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

/// Fills each file's [`File::carried`] with the tellings the work's questions asked about that are its change on main's
/// file as it is now: those of the same lines and another file of main's, where git's three way merge of that change with
/// main's file as it was and as it is gives the file's content. Any other end of the merge (a conflict, content it cannot
/// merge, an object it has not) makes another change, so that it is asked about. A git that cannot make the comparison,
/// by not starting, by not knowing an option or by a signal, fails the look.
pub(crate) async fn carry(place: &Place, work: &Work, words: &AskProtected, change: &mut Change) -> Result<(), String> {
    let approvals = Approvals::of(work, &[words]);
    for file in &mut change.files {
        approvals.carry(place, file).await?;
    }
    Ok(())
}

/// A version of the question that was answered, as the answers are read: the files it asked about, why it said each is
/// changed, and whether the answer lets them merge.
struct Answer<'w> {
    files: BTreeMap<String, Kept>,
    reasons: &'w BTreeMap<String, String>,
    lets: bool,
}

/// The answered versions of these questions, oldest answer first.
fn answered<'w>(work: &'w Work, words: &[&AskProtected]) -> Vec<Answer<'w>> {
    let records = &work.records;
    let mut answers: Vec<&Answered> = (records.answers.iter())
        .filter(|a| words.iter().any(|words| a.question == words.name))
        .collect();
    answers.sort_by_key(|answer| answer.at);
    (answers.into_iter())
        .filter_map(|answer| {
            let version =
                (records.questions.iter()).find(|q| q.engine && q.name == answer.question && q.at == answer.version)?;
            match work.question(version)? {
                Question::Asked { about, reasons, .. } => Some(Answer {
                    files: kept(about.as_deref()?),
                    reasons,
                    lets: words
                        .iter()
                        .any(|w| w.name == answer.question && w.merges == answer.option),
                }),
                Question::Withdrawn { .. } => None,
            }
        })
        .collect()
}

/// For each of these files whose very change was turned down, by its path, the reasons the versions turned down were
/// asked with, oldest answer first, `None` for one that said none. A file is not among them where its change was never
/// turned down, or the latest answer about it lets it merge.
fn turned_down(work: &Work, words: &AskProtected, files: &[&File]) -> BTreeMap<String, Vec<Option<String>>> {
    let answered = answered(work, &[words]);
    let mut past = BTreeMap::new();
    for file in files {
        let about_it = (answered.iter()).filter(|a| a.files.get(&file.path).is_some_and(|kept| kept.is(file)));
        let (mut reasons, mut let_last) = (Vec::new(), false);
        for answer in about_it {
            let_last = answer.lets;
            if !answer.lets {
                reasons.push(answer.reasons.get(&file.path).cloned());
            }
        }
        if !let_last && !reasons.is_empty() {
            past.insert(file.path.clone(), reasons);
        }
    }
    past
}

/// Git 2.53.0 can abort in `merge-file --object-id`. One `cat-file --batch` reads all four
/// blobs so the same three-way merge can use private files. Compare the result byte for byte.
async fn carries(place: &Place, now: &Told, then: &Told) -> Result<bool, String> {
    use std::os::unix::fs::PermissionsExt;

    let blobs = git::original_objects(&place.dir, &[&now.from, &then.from, &then.to, &now.to]).await?;
    let [Some(main), Some(base), Some(change), Some(expected)] = blobs.as_slice() else {
        // A missing old object cannot establish that the change was approved.
        return Ok(false);
    };
    if [main, base, change, expected].iter().any(|o| o.kind != "blob") {
        return Ok(false);
    }
    let dir = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .map_err(|e| format!("no directory for the protected file comparison: {e}"))?;
    for (name, blob) in [("main", main), ("base", base), ("change", change)] {
        std::fs::write(dir.path().join(name), &blob.content).map_err(|e| format!("writing {name}: {e}"))?;
    }
    let merged = git::said(Git::Read, dir.path(), &["merge-file", "main", "base", "change"]).await?;
    match merged.code {
        Some(0) => Ok(
            std::fs::read(dir.path().join("main")).map_err(|e| format!("reading the merge: {e}"))? == expected.content,
        ),
        Some(129) | None => Err(format!(
            "git merge-file could not compare the protected change: {}",
            merged.err
        )),
        // A conflict or a file git cannot merge, such as a binary, needs a fresh answer.
        Some(_) => Ok(false),
    }
}

/// What the owner answered and was asked of the files under the protected paths, read once of the records.
#[derive(Clone, Debug, Default)]
pub(crate) struct Approvals {
    /// Each answered version of the engine's question, in the order of the answers: its files and whether the answer
    /// let them merge.
    answered: Vec<(BTreeMap<String, Kept>, bool)>,
    /// Each version of the engine's question that asked, the latest first: its files and why it says each is changed.
    asked: Vec<(BTreeMap<String, Kept>, BTreeMap<String, String>)>,
}

impl Approvals {
    /// Of the questions in these words, read as one.
    pub(crate) fn of(work: &Work, words: &[&AskProtected]) -> Approvals {
        let answered = (answered(work, words).into_iter())
            .map(|answer| (answer.files, answer.lets))
            .collect();
        let mut versions: Vec<_> = (work.records.questions.iter())
            .filter(|q| q.engine && words.iter().any(|words| q.name == words.name))
            .collect();
        versions.sort_by_key(|q| std::cmp::Reverse(q.at));
        let asked = (versions.into_iter())
            .filter_map(|q| match work.question(q)? {
                Question::Asked { about, reasons, .. } => Some((kept(about.as_deref()?), reasons.clone())),
                Question::Withdrawn { .. } => None,
            })
            .collect();
        Approvals { answered, asked }
    }

    /// Fills the file's [`File::carried`] ([`carry`]).
    pub(crate) async fn carry(&self, place: &Place, file: &mut File) -> Result<(), String> {
        let mut compared: Vec<&Told> = Vec::new();
        for (files, _) in &self.asked {
            let Some(Kept::Told(told)) = files.get(&file.path) else {
                continue;
            };
            if told.lines != file.told.lines || told.from == file.told.from || compared.contains(&told) {
                continue;
            }
            compared.push(told);
            if carries(place, &file.told, told).await? {
                file.carried.push(told.clone());
            }
        }
        Ok(())
    }

    /// Whether the owner let the file's change as it is merge: he answered a question that asked about it with the
    /// option `merges` names, and answered none that asked about the file with another option since, since that option
    /// takes back the whole change of each file it is asked about.
    pub(crate) fn lets_merge(&self, file: &File) -> bool {
        (self.answered.iter()).fold(false, |merges, (files, lets)| match files.get(&file.path) {
            Some(kept) => *lets && (merges || kept.is(file)),
            None => merges,
        })
    }

    /// Whether a question of the engine's asked about the file's change as it is.
    pub(crate) fn holds(&self, file: &File) -> bool {
        (self.asked.iter()).any(|(files, _)| files.get(&file.path).is_some_and(|kept| kept.is(file)))
    }

    /// Why the latest question that asked about the file's change as it is says it is made, where it says.
    pub(crate) fn why(&self, file: &File) -> Option<String> {
        (self.asked.iter())
            .filter(|(files, _)| files.get(&file.path).is_some_and(|kept| kept.is(file)))
            .find_map(|(_, reasons)| reasons.get(&file.path).filter(|why| !why.trim().is_empty()).cloned())
    }
}

/// The files of the change the owner has not let merge ([`Approvals::lets_merge`]), in the change's order.
pub(crate) fn held<'c>(work: &Work, words: &AskProtected, change: &'c Change) -> Vec<&'c File> {
    let approvals = Approvals::of(work, &[words]);
    change.files.iter().filter(|file| !approvals.lets_merge(file)).collect()
}

/// Whether a return of the work keeps the file's change as it is, with a reason or without one.
fn kept_by_a_return(work: &Work, file: &File) -> bool {
    (work.back.values()).any(|back| match &**back {
        work::Back::Returned { protected_reasons, .. } => (protected_reasons.get(&file.path))
            .is_some_and(|r| crate::reasons::holds(&r.told, r.worktree.as_deref(), file)),
        _ => false,
    })
}

/// What a return keeps of these files of a change: each with its change, and why the work changes it as `given` says,
/// none where it says nothing; a file of which it says nothing only where no return and no question of the engine's
/// holds its change yet, unless `every` one is to be kept. `worktree` is the files of the change as the worktree holds
/// them, where it holds more or other than the branch: a file whose change there is another is kept with that too, and
/// a file only the worktree changes is kept only where a reason is given. A reason found for the worktree's change
/// alone is kept again with the change as it now is.
pub(crate) fn entries(
    work: &Work,
    words: &[&AskProtected],
    files: &[&File],
    worktree: &[File],
    given: &BTreeMap<String, String>,
    every: bool,
) -> Result<BTreeMap<String, work::Reasoned>, String> {
    let approvals = Approvals::of(work, words);
    let mut entries = BTreeMap::new();
    let said = |path: &str| {
        (given.get(path))
            .map(|why| why.trim().to_string())
            .filter(|why| !why.is_empty())
    };
    for file in files {
        let mut why = said(&file.path);
        if why.is_none() {
            match crate::reasons::kept_protected(work, file) {
                Some((kept, false)) => why = Some(kept),
                Some((_, true)) if !every => continue,
                _ if !every && (approvals.holds(file) || kept_by_a_return(work, file)) => continue,
                _ => {}
            }
        }
        // The worktree's content is the one a reason was given with, and no later round's that gave none.
        let given_now = said(&file.path).is_some();
        let other = worktree
            .iter()
            .find(|w| given_now && w.path == file.path && w.told != file.told);
        entries.insert(file.path.clone(), reasoned(file, other, why)?);
    }
    for file in worktree.iter().filter(|w| files.iter().all(|f| f.path != w.path)) {
        if let Some(why) = said(&file.path) {
            entries.insert(file.path.clone(), reasoned(file, None, Some(why))?);
        }
    }
    Ok(entries)
}

fn reasoned(file: &File, worktree: Option<&File>, why: Option<String>) -> Result<work::Reasoned, String> {
    let kept = |file: &File| {
        serde_json::to_string(&file.told).map_err(|e| format!("the change of {} could not be kept: {e}", file.path))
    };
    Ok(work::Reasoned {
        why,
        told: kept(file)?,
        worktree: worktree.map(kept).transpose()?,
    })
}

/// Why the work changes each of these files, by its path: as `given` says it, a return's `protected_changes`, where it
/// says it; else as the latest return that gave a reason for the file's change as it is said it; else as the question
/// that stands says it of that change. A file of which neither says, or
/// says nothing but whitespace, has none.
fn reasons(
    work: &Work,
    standing: Option<&Standing>,
    files: &[&File],
    given: &BTreeMap<String, String>,
) -> BTreeMap<String, String> {
    let said = |why: &&String| !why.trim().is_empty();
    let mut reasons = BTreeMap::new();
    for file in files {
        let returned = given.get(&file.path).filter(said);
        let standing_says = (standing.filter(|s| s.of(file)))
            .and_then(|s| s.reasons.get(&file.path))
            .filter(said);
        let kept = crate::reasons::kept_protected(work, file).map(|(why, _)| why);
        if let Some(why) = returned.or(kept.as_ref()).or(standing_says) {
            reasons.insert(file.path.clone(), why.trim().to_string());
        }
    }
    reasons
}

/// What the engine asks of the change in these words, where it is to ask anything, as the check before the merge asks
/// it: of the files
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
    notes: &Notes,
) -> Option<Question> {
    let standing = standing(work, words);
    let held = held(work, words, change);
    let reasons = reasons(work, standing.as_ref(), &held, given);
    let before = before(&turned_down(work, words, &held));
    let shown = Shown {
        files: &held,
        reasons,
        notes,
        before: &before,
    };
    asked(standing.as_ref(), words, change, shown, true)
}

/// By a file's path, why it was asked with when its change was last turned down.
type Before = BTreeMap<String, Option<String>>;

/// What the question shows of the files it asks about: each file, why the work changes it, what the engine says beside
/// it, and why it was asked before where its change was turned down.
struct Shown<'s, 'f> {
    files: &'s [&'f File],
    reasons: BTreeMap<String, String>,
    notes: &'s Notes,
    before: &'s Before,
}

/// Why each of the files turned down ([`turned_down`]) was asked with when it last was ([`Before`]).
fn before(past: &BTreeMap<String, Vec<Option<String>>>) -> Before {
    (past.iter())
        .filter_map(|(path, reasons)| Some((path.clone(), reasons.last()?.clone())))
        .collect()
}

/// What [`asking`] says, of a change and of the files of it the owner has not let merge, with the reasons of those; the
/// question, where one is asked, holds the work or not, as `waits` says.
fn asked(
    standing: Option<&Standing>,
    words: &AskProtected,
    change: &Change,
    Shown {
        files: held,
        reasons,
        notes,
        before,
    }: Shown<'_, '_>,
    waits: bool,
) -> Option<Question> {
    if held.is_empty() {
        let gone = |s: &&Standing| s.stands && (change.files.is_empty() || !s.answered);
        return standing.filter(gone).map(|_| Question::Withdrawn {
            name: words.name.clone(),
            why: words.withdrawn.clone(),
        });
    }
    // A question that stands without a note the engine has for a file is asked again with it.
    let noted = |s: &Standing| notes.values().all(|note| s.ask.contains(note.as_str()));
    if standing.is_some_and(|s| s.of_all(held) && !s.answered && s.reasons == reasons && noted(s)) {
        return None;
    }
    let files: Vec<String> = (held.iter())
        .map(|file| {
            // default: a file with no reason is shown with the engine's own words for none (`no_reason`), not as
            // explained.
            let why = reasons.get(&file.path).unwrap_or(&words.no_reason);
            let (added, removed) = file.words();
            let (added, removed) = (added.to_string(), removed.to_string());
            let places = [
                ("path", file.path.as_str()),
                ("added", added.as_str()),
                ("removed", removed.as_str()),
                ("why", why.as_str()),
                ("diff", file.diff.as_str()),
            ];
            let mut text = fill(&words.file, &places);
            if let Some(why) = before.get(&file.path) {
                // default: a version that said no reason is shown with the engine's words for none (`no_reason`).
                let why = why.as_ref().unwrap_or(&words.no_reason);
                text = format!("{text}\n\n{}", fill(&words.refused_before, &[("why", why)]));
            }
            match notes.get(&file.path) {
                Some(note) => format!("{text}\n\n{note}"),
                None => text,
            }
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
    /// What it asks of a protected file, where it asks anything.
    pub(crate) asks: Option<Question>,
    /// What it asks that the owner alone answers ([`Parts::owners`]).
    pub(crate) asks_owner: Option<Question>,
    /// What the return keeps of the files of the change ([`entries`]).
    pub(crate) reasons: BTreeMap<String, work::Reasoned>,
    /// The path of each file of the change of which neither the return nor the question that stands says why, and that
    /// the owner did not let merge: the return is sent back for them.
    pub(crate) unexplained: Vec<String>,
    /// The path of each file whose change the owner turned down and the work left as it was with no new reason, where
    /// the return does the cell's work and the cell is the one the answer runs, which is sent back for them.
    pub(crate) refused: Vec<String>,
}

/// What the engine finds of the work's change under the protected paths at the head of its branch as a round ends,
/// the round's return saying why the work changes each file (`given`), with what the returns of its run sent back before
/// it said of others: the early notice of what the check before the merge holds the work to. Where a file the owner
/// has not let merge has no reason ([`reasons`]), nothing is asked, and the return, of either kind, is sent back for each
/// such file. A file whose change the owner turned down ([`turned_down`]) and that no reason of the return or of the
/// unanswered question is new for is not asked about; where `answers_here` says the return does the cell's work and the
/// cell is the one the answer runs, it is sent back for it, in the same return as for the unexplained files. The change
/// is taken from `base`, where the work's branch left main, which a project that protects no path is not given.
pub(crate) async fn look(
    place: &Place,
    base: Option<&str>,
    (paths, temporary, judging): (&[String], &[String], Option<&Judging>),
    of: Asked<'_>,
    work: &Work,
    (given, answers_here): (&BTreeMap<String, String>, bool),
    snapshot: Option<&str>,
) -> Result<Looked, String> {
    let head = place.reference();
    let mut change = match base {
        Some(base) => change(place, base, &head, paths).await?,
        None if paths.is_empty() => Change::default(),
        None => {
            return Err("the protected paths were to be looked at without where the work's branch left main".into());
        }
    };
    if let Some(base) = base {
        prepare(place, work, of, (base, base, &head), &mut change).await?;
    }
    let worktree = match (base, snapshot) {
        (Some(base), Some(tree)) => crate::file_changes::change(place, base, tree, paths).await?.files,
        // default: a round that ends with nothing uncommitted under the paths has no other change to keep a reason with.
        _ => Vec::new(),
    };
    let files: Vec<&File> = change.files.iter().collect();
    let kept_now = entries(work, &of.all(), &files, &worktree, given, false)?;
    let parts = parted(work, of, change, given);
    let mut looked = Looked {
        reasons: kept_now,
        ..Looked::default()
    };
    let answered = look_at(work, of.words, &parts.answered, temporary, given);
    let owners = (of.owners()).map(|words| (words, look_at(work, words, &parts.owners, temporary, given)));
    for part in [Some(&answered), owners.as_ref().map(|(_, part)| part)]
        .into_iter()
        .flatten()
    {
        looked.unexplained.extend(part.unexplained.iter().cloned());
        looked.refused.extend(part.refused.iter().cloned());
    }
    if !answers_here {
        looked.refused.clear();
    }
    if !looked.unexplained.is_empty() || !looked.refused.is_empty() {
        return Ok(looked);
    }
    looked.asks = answered.asks(of.words, &parts.answered, judging, &head).await;
    if let Some((words, part)) = owners {
        looked.asks_owner = part.asks(words, &parts.owners, judging, &head).await;
    }
    Ok(looked)
}

/// What a look finds of the files of one question: those it is to ask of, why the work changes each, and those it is
/// not asked of, [`Looked::unexplained`] and [`Looked::refused`].
struct Part<'c> {
    standing: Option<Standing>,
    held: Vec<&'c File>,
    reasons: BTreeMap<String, String>,
    before: Before,
    unexplained: Vec<String>,
    refused: Vec<String>,
}

impl Part<'_> {
    /// What the engine asks of them, in these words.
    async fn asks(
        self,
        words: &AskProtected,
        change: &Change,
        judging: Option<&Judging>,
        head: &str,
    ) -> Option<Question> {
        let notes = notes(judging, words, &self.held, head).await;
        let shown = Shown {
            files: &self.held,
            reasons: self.reasons,
            notes: &notes,
            before: &self.before,
        };
        asked(self.standing.as_ref(), words, change, shown, false)
    }
}

fn look_at<'c>(
    work: &Work,
    words: &AskProtected,
    change: &'c Change,
    temporary: &[String],
    given: &BTreeMap<String, String>,
) -> Part<'c> {
    let standing = standing(work, words);
    let mut held = held(work, words, change);
    held.retain(|file| !never_merges(temporary, file));
    let mut reasons = reasons(work, standing.as_ref(), &held, given);
    let past = turned_down(work, words, &held);
    let before = before(&past);
    let mut refused = Vec::new();
    held.retain(|file| {
        let Some(past) = past.get(&file.path) else {
            return true;
        };
        // A reason is new where no version turned down was asked with it: the return's, or else the one the
        // unanswered question already stands with.
        let new = |why: &String| !why.trim().is_empty() && !past.iter().any(|p| p.as_deref() == Some(why.trim()));
        let returned = given.get(&file.path).filter(|why| new(why));
        let standing_says = (standing.as_ref())
            .filter(|s| !s.answered && s.of(file))
            .and_then(|s| s.reasons.get(&file.path))
            .filter(|why| new(why));
        let kept = crate::reasons::kept_protected(work, file)
            .map(|(why, _)| why)
            .filter(|why| new(why));
        match returned.or(kept.as_ref()).or(standing_says) {
            Some(why) => {
                reasons.insert(file.path.clone(), why.trim().to_string());
                true
            }
            None => {
                reasons.remove(&file.path);
                refused.push(file.path.clone());
                false
            }
        }
    });
    let unexplained: Vec<String> = (held.iter())
        .filter(|file| !reasons.contains_key(&file.path))
        .map(|file| file.path.clone())
        .collect();
    Part {
        standing,
        held,
        reasons,
        before,
        unexplained,
        refused,
    }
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

    /// The paths the tests' project protects.
    fn paths() -> Vec<String> {
        vec!["AGENTS.md".to_string(), "flow/".to_string()]
    }

    /// The question's words, as the repository's flow files write them.
    fn words() -> AskProtected {
        crate::acts::asks().protected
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
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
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

    /// What the engine finds as a round of the cell the answer runs ends with the work's branch as it is, the round's
    /// return saying this of why.
    async fn found(
        repo: &Repo,
        place: &Place,
        work: &Work,
        given: &BTreeMap<String, String>,
    ) -> Result<Looked, String> {
        found_at(repo, place, work, (given, true)).await
    }

    /// As [`found`], of a round of the cell the answer runs where `answers_here` says so, else of another.
    async fn found_at(
        repo: &Repo,
        place: &Place,
        work: &Work,
        said: (&BTreeMap<String, String>, bool),
    ) -> Result<Looked, String> {
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await?;
        look(
            place,
            Some(&base),
            (&paths(), &[], None),
            Asked::alone(&words()),
            work,
            said,
            None,
        )
        .await
    }

    /// What the engine asks as a round ends with the work's branch as it is, its return saying why of every file the
    /// tests change, so that nothing is unexplained.
    async fn looked(repo: &Repo, place: &Place, work: &Work) -> Result<Option<Question>, String> {
        let looked = found(repo, place, work, &every_reason()).await?;
        assert_eq!(looked.unexplained, Vec::<String>::new(), "every file has its reason");
        Ok(looked.asks)
    }

    /// Item #1833: an answered question the engine wrote in the words of `asks.toml` is given without any file's
    /// difference, each file's path and reason kept, though a difference holds fences of its own.
    #[tokio::test]
    async fn an_answered_question_of_two_files_is_given_without_either_difference() {
        let (repo, place) = started().await;
        commits(
            &place.dir,
            "AGENTS.md",
            "first-added-line\n```\nfenced-added-line\n```\n",
        );
        commits(&place.dir, "flow/cell.toml", "second-added-line\n");
        let question = looked(&repo, &place, &Work::default()).await.unwrap().expect("it asks");
        let Question::Asked { ask, .. } = &question else {
            panic!("it asks: {question:?}");
        };
        let ask = ask.clone();
        let work = asked_with(question, Some(1));
        let entry = work.records.latest_asked(&words().name).expect("asked").at;
        let (shorter, added) =
            context::shortened(&work.records, Seq(entry.0 + 1), None, &ask, "(left out)").expect("it is shortened");
        for kept in [
            "`AGENTS.md`",
            "`flow/cell.toml`",
            "The guide must say it.",
            "The flow needs the cell.",
        ] {
            assert!(shorter.contains(kept), "{kept}: {shorter}");
        }
        for gone in [
            "first-added-line",
            "fenced-added-line",
            "second-added-line",
            "diff --git",
        ] {
            assert!(!shorter.contains(gone), "{gone}: {shorter}");
        }
        assert_eq!(added.len(), 2, "{shorter}");
        for (from, to) in added {
            assert_eq!(&shorter[from..to], "(left out)", "{shorter}");
        }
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
            work.records.push_started(Started {
                run,
                cell: "build".into(),
                at: at(0),
                because: Vec::new(),
                basis: Default::default(),
            });
            work.records.push_returned(Returned {
                run,
                at: at(1),
                ended: decide::Ending::CameBack,
                calls_line: None,
                failed: None,
            });
            let withdrawn = matches!(question, Question::Withdrawn { .. });
            work.records.push_questions(Questioned {
                name: question.name().to_string(),
                cell: "build".into(),
                run,
                engine: true,
                waits: !withdrawn,
                withdrawn,
                at: at(2),
            });
            if let Some(option) = *answer {
                work.records.push_answers(Answered {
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
                expected: Default::default(),
                protected_reasons: Default::default(),
                branch_tree: None,
            };
            work.back.insert((run, 1), back.into());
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
        let mut change = change_at(place, "main", &head, &paths()).await.unwrap();
        carry(place, work, &words(), &mut change).await.unwrap();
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
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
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
        let nothing = found(&repo, &place, &Work::default(), &BTreeMap::new()).await;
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
        let none = found(&repo, &place, &work, &BTreeMap::new()).await.unwrap();
        assert_eq!(none.asks, None, "nothing is asked before the work says why");
        assert_eq!(none.unexplained, ["AGENTS.md", "flow/cell.toml"]);
        // A reason of one file leaves the other unexplained, and a reason of nothing but whitespace is none.
        let said = because(&[("AGENTS.md", "The guide must say it."), ("flow/cell.toml", "  \n")]);
        let one = found(&repo, &place, &work, &said).await.unwrap();
        assert_eq!((one.asks, one.unexplained), (None, vec!["flow/cell.toml".to_string()]));
        // A reason of a file the work does not change explains nothing.
        let elsewhere = because(&[
            ("flow/other.toml", "Not changed."),
            ("AGENTS.md", "The guide must say it."),
        ]);
        let other = found(&repo, &place, &work, &elsewhere).await.unwrap();
        assert_eq!(other.unexplained, ["flow/cell.toml"]);
    }

    #[tokio::test]
    async fn a_change_taken_back_in_the_work_asks_nothing_and_needs_no_reason() {
        let (repo, place) = started().await;
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
        let nothing = found(&repo, &place, &Work::default(), &BTreeMap::new()).await;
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
        let asked = found(&repo, &place, &Work::default(), &first)
            .await
            .unwrap()
            .asks
            .unwrap();
        for answer in [None, Some(words().merges)] {
            let work = asked_with(asked.clone(), answer);
            // A later round that says nothing of the file as it is, or says the same, asks nothing. What it says is
            // kept with its return.
            assert_eq!(
                found(&repo, &place, &work, &BTreeMap::new()).await,
                Ok(Looked::default())
            );
            let same = found(&repo, &place, &work, &first).await.unwrap();
            assert_eq!(
                (&same.asks, &same.unexplained, &same.refused),
                (&None, &Vec::new(), &Vec::new())
            );
            assert_eq!(same.reasons["AGENTS.md"].why.as_deref(), Some("The guide must say it."));
        }
        // Changed again, the file needs a reason of its own, and is asked anew with it.
        let work = asked_with(asked.clone(), Some(words().merges));
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        let none = found(&repo, &place, &work, &BTreeMap::new()).await.unwrap();
        assert_eq!((none.asks, none.unexplained), (None, vec!["AGENTS.md".to_string()]));
        let second = because(&[("AGENTS.md", "The rules changed again.")]);
        let anew = found(&repo, &place, &work, &second).await.unwrap();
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
        let asked = found(&repo, &place, &Work::default(), &first)
            .await
            .unwrap()
            .asks
            .unwrap();
        let other = because(&[("AGENTS.md", "The guide must say it, and why.")]);
        let waiting = asked_with(asked.clone(), None);
        let anew = found(&repo, &place, &waiting, &other).await.unwrap().asks;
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
        // The yes stands, and what the return says is kept with it.
        let held = found(&repo, &place, &let_it, &other).await.unwrap();
        assert_eq!(
            (&held.asks, &held.unexplained, &held.refused),
            (&None, &Vec::new(), &Vec::new())
        );
        assert_eq!(
            held.reasons["AGENTS.md"].why.as_deref(),
            Some("The guide must say it, and why.")
        );
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        // The check's question says no reason: a reason a round gives after the owner's yes to it asks nothing.
        let unexplained = asking(&Work::default(), &words(), &change, &BTreeMap::new(), &Notes::new()).unwrap();
        let let_it = asked_with(unexplained, Some(words().merges));
        let after = found(&repo, &place, &let_it, &first).await.unwrap();
        assert_eq!(
            (&after.asks, &after.unexplained, &after.refused),
            (&None, &Vec::new(), &Vec::new())
        );
        assert_eq!(
            after.reasons["AGENTS.md"].why.as_deref(),
            Some("The guide must say it.")
        );
    }

    #[tokio::test]
    async fn the_check_asks_with_the_reasons_the_question_says_and_says_a_file_no_round_explained_has_none() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths()).await.unwrap();
        let Some(Question::Asked { ask, reasons, .. }) =
            asking(&Work::default(), &words(), &change, &BTreeMap::new(), &Notes::new())
        else {
            panic!("nothing is asked");
        };
        let says_none = format!("{}diff --git", file_head("AGENTS.md", 1, 0, &words().no_reason));
        assert!(ask.contains(&says_none), "{ask}");
        assert!(reasons.is_empty());
        // The owner's yes to it as it is needs no reason after it: a later round is not sent back, and nothing is asked.
        let backstop = asking(&Work::default(), &words(), &change, &BTreeMap::new(), &Notes::new()).unwrap();
        let let_it = asked_with(backstop.clone(), Some(words().merges));
        assert_eq!(
            found(&repo, &place, &let_it, &BTreeMap::new()).await,
            Ok(Looked::default())
        );
        // Any other answer leaves the work to take it back, change it, or give a reason.
        let other = if words().merges == 1 { 2 } else { 1 };
        let no = found(&repo, &place, &asked_with(backstop, Some(other)), &BTreeMap::new())
            .await
            .unwrap();
        assert_eq!((no.unexplained, no.refused), (vec![], vec!["AGENTS.md".to_string()]));
        // Of a change the question that stands says why, the check asks again, where it must, with that reason.
        let first = because(&[("AGENTS.md", "The guide must say it.")]);
        let asked = found(&repo, &place, &Work::default(), &first)
            .await
            .unwrap()
            .asks
            .unwrap();
        let other = if words().merges == 1 { 2 } else { 1 };
        let taken_back = asked_with(asked, Some(other));
        let Some(Question::Asked { ask, .. }) = asking(&taken_back, &words(), &change, &BTreeMap::new(), &Notes::new())
        else {
            panic!("the change is not asked anew");
        };
        assert!(
            ask.contains(&file_head("AGENTS.md", 1, 0, "The guide must say it.")),
            "{ask}"
        );
    }

    // A note the engine has of a file, as of the declaration it cannot use as the change leaves it, is put beside the
    // file in the question; a question that stands unanswered without the note is asked again with it, and one that
    // has it is not asked again; a file the owner let merge asks nothing whatever the note. Milliseconds alone; the one
    // test of the note in a question and of the question asked again for it.
    #[tokio::test]
    async fn a_note_of_the_declaration_is_asked_beside_its_file_and_a_question_that_stands_without_it_is_asked_again() {
        let (_repo, place) = started().await;
        let declaration = flow::agents::DECLARATION;
        commits(&place.dir, declaration, "tree = \"design/\"\n");
        let head = place.reference();
        let protected = vec![declaration.to_string()];
        let change = change_at(&place, "main", &head, &protected).await.unwrap();
        let note = fill(&words().declaration_unusable, &[("why", "unknown key `nonsense`.")]);
        assert!(note.contains("unknown key `nonsense`."), "{note}");
        let notes = Notes::from([(declaration.to_string(), note.clone())]);
        let plain = asking(&Work::default(), &words(), &change, &BTreeMap::new(), &Notes::new()).unwrap();
        let Question::Asked { ask, .. } = &plain else {
            panic!("nothing is asked");
        };
        assert!(!ask.contains("nonsense"), "{ask}");
        // The question that stands has no note: it is asked again with it, beside the file.
        let standing = asked_with(plain.clone(), None);
        let Some(Question::Asked { ask, .. }) = asking(&standing, &words(), &change, &BTreeMap::new(), &notes) else {
            panic!("a question without the note is not asked again");
        };
        assert!(ask.contains(&note), "{ask}");
        let (before, after) = (ask.find("+tree"), ask.find(&note));
        assert!(before < after, "the note comes after the file's change: {ask}");
        // The one that has it is asked no more, and a file the owner let merge is asked of no more whatever the note.
        let noted = asking(&standing, &words(), &change, &BTreeMap::new(), &notes).unwrap();
        let standing = asked_with(noted, None);
        assert_eq!(asking(&standing, &words(), &change, &BTreeMap::new(), &notes), None);
        let let_it = asked_with(plain, Some(words().merges));
        assert_eq!(asking(&let_it, &words(), &change, &BTreeMap::new(), &notes), None);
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
        let none = found(&repo, &place, &work, &BTreeMap::new()).await;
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
        let withdrawn = found(&repo, &place, &work, &BTreeMap::new()).await;
        assert_eq!(
            withdrawn,
            Ok(Looked {
                asks: Some(Question::Withdrawn {
                    name: "protected_files".to_string(),
                    why: words().withdrawn,
                }),
                ..Looked::default()
            })
        );
        let work = asked_with(withdrawn.unwrap().asks.unwrap(), None);
        assert_eq!(looked(&repo, &place, &work).await, Ok(None));
        assert_eq!(looked(&repo, &place, &Work::default()).await, Ok(None));
        // Made again as it was, the change is not explained by the question withdrawn.
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let again = found(&repo, &place, &work, &BTreeMap::new()).await.unwrap();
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
            asking(&unanswered, &words, &change, &none, &Notes::new()),
            None,
            "it stands unanswered"
        );
        let let_it = asked_with(asked.clone(), Some(words.merges));
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        assert_eq!(asking(&let_it, &words, &change, &none, &Notes::new()), None);
        let taken_back = asked_with(asked, Some(options().1));
        assert_eq!(
            holds(&place, &taken_back).await,
            ["AGENTS.md"],
            "another option is no yes"
        );
        let anew = asking(&taken_back, &words, &change, &none, &Notes::new());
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
            let nothing = found(&repo, &place, &work, &BTreeMap::new()).await;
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

    // Main changing the file elsewhere keeps the owner's yes, and does not make the same lines moved to another place
    // the change they let merge.
    #[tokio::test]
    async fn the_same_lines_moved_once_main_changed_the_file_are_another_change() {
        let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(3, "3\nlimit = 5")]));
        let let_it = asked_with(question(&repo, &place, &Work::default()).await, Some(options().0));
        commits(&repo.project.repo, "flow/cell.toml", &lines_with(&[(12, "twelve")]));
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
        let moved = lines_with(&[(9, "9\nlimit = 5"), (12, "twelve")]);
        commits(&place.dir, "flow/cell.toml", &moved);
        assert_eq!(holds(&place, &let_it).await, ["flow/cell.toml"]);
    }

    // A change the owner turned down, left as it was with no new reason, is not asked again as a later round ends.
    #[tokio::test]
    async fn a_change_turned_down_and_left_as_it_was_is_not_asked_again_as_a_round_ends() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let turned_down = asked_with(question(&repo, &place, &Work::default()).await, Some(options().1));
        let looked = found(&repo, &place, &turned_down, &BTreeMap::new()).await;
        assert_eq!(
            looked,
            Ok(Looked {
                refused: vec!["AGENTS.md".to_string()],
                ..Looked::default()
            })
        );
        // Another cell is not sent back, and nothing is asked of it.
        let elsewhere = found_at(&repo, &place, &turned_down, (&BTreeMap::new(), false)).await;
        assert_eq!(elsewhere, Ok(Looked::default()));
        // The same reason it was turned down with is nothing new.
        let again = because(&every_reason_of_the_guide());
        let same = found(&repo, &place, &turned_down, &again).await.unwrap();
        assert_eq!((same.asks, same.refused), (None, vec!["AGENTS.md".to_string()]));
        // The check asks and holds it still, saying it was turned down.
        assert_eq!(holds(&place, &turned_down).await, ["AGENTS.md"]);
        let change = change_at(&place, "main", &place.reference(), &paths()).await.unwrap();
        let asked = asking(&turned_down, &words(), &change, &BTreeMap::new(), &Notes::new());
        assert!(
            matches!(&asked, Some(Question::Asked { ask, .. }) if ask.contains(&was_turned_down("The guide must say it."))),
            "{asked:?}"
        );
    }

    /// What the engine finds as a round ends with the worktree as it is, the files it does not commit among it.
    async fn left(repo: &Repo, place: &Place, work: &Work, given: &[(&str, &str)]) -> Looked {
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await
        .unwrap();
        let tree = git::snapshot(&place.dir, &place.reference(), &paths()).await.unwrap();
        let said = (&because(given), true);
        look(
            place,
            Some(&base),
            (&paths(), &[], None),
            Asked::alone(&words()),
            work,
            said,
            tree.as_deref(),
        )
        .await
        .unwrap()
    }

    /// Keeps in the work's records a round whose return was looked at.
    fn round_kept(work: &mut Work, looked: &Looked) {
        let back = Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: Default::default(),
            protected_reasons: Box::new(looked.reasons.clone()),
            branch_tree: None,
        };
        crate::reasons::tests::came_back(work, RunId(9), back);
    }

    // A reason given for a change not committed is for that content: committed as it was, it stands; edited before the
    // commit, it is asked for again. Fails where the reason is for the path alone, or only for what is committed.
    #[tokio::test]
    async fn a_reason_given_for_a_change_not_committed_holds_for_that_content_alone() {
        for (committed, unexplained) in [("Rules.\n", vec![]), ("Other rules.\n", vec!["AGENTS.md".to_string()])] {
            let (repo, place) = started().await;
            std::fs::write(place.dir.join("AGENTS.md"), "Rules.\n").unwrap();
            let first = left(
                &repo,
                &place,
                &Work::default(),
                &[("AGENTS.md", "The guide must say it.")],
            )
            .await;
            commits(&place.dir, "AGENTS.md", committed);
            let mut work = Work::default();
            round_kept(&mut work, &first);
            let later = left(&repo, &place, &work, &[]).await;
            assert_eq!(later.unexplained, unexplained, "{committed}");
        }
    }

    // A reason given for a committed change with a stray edit beside it holds for both: the edit restored, and the edit
    // committed, after which it is kept with the change as it is. Fails where the reason is asked for again.
    #[tokio::test]
    async fn a_reason_given_with_a_stray_edit_holds_with_the_edit_restored() {
        a_reason_given_with_a_stray_edit_holds(true).await;
    }

    #[tokio::test]
    async fn a_reason_given_with_a_stray_edit_holds_with_the_edit_committed() {
        a_reason_given_with_a_stray_edit_holds(false).await;
    }

    async fn a_reason_given_with_a_stray_edit_holds(restored: bool) {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        std::fs::write(place.dir.join("AGENTS.md"), "Rules.\nStray.\n").unwrap();
        let first = left(
            &repo,
            &place,
            &Work::default(),
            &[("AGENTS.md", "The guide must say it.")],
        )
        .await;
        match restored {
            true => {
                run(&place.dir, &["checkout", "-q", "--", "AGENTS.md"]);
            }
            false => commits(&place.dir, "AGENTS.md", "Rules.\nStray.\n"),
        }
        let mut work = Work::default();
        round_kept(&mut work, &first);
        let later = left(&repo, &place, &work, &[]).await;
        assert_eq!(later.unexplained, Vec::<String>::new());
        let asked = later.asks.expect("the owner is asked");
        assert!(
            matches!(&asked, Question::Asked { reasons, .. } if reasons["AGENTS.md"] == "The guide must say it."),
            "{asked:?}"
        );
        if !restored {
            // The review's list of the head with the edit in, from what the records keep and what this round adds.
            let head = run(&place.dir, &["rev-parse", "HEAD"]);
            let (flow, paths) = (crate::reasons::tests::flow(), crate::reasons::tests::paths());
            let mut lists = crate::reasons::Lists::of(&flow, &work, paths);
            lists.add(&Default::default(), &later.reasons);
            let listed = lists
                .read(&place, ("refs/heads/main", Default::default()), &head, true)
                .await
                .unwrap();
            assert!(
                listed
                    .iter()
                    .any(|(_, text)| text == "`AGENTS.md`: The guide must say it."),
                "{listed:?}"
            );
        }
    }

    // A change turned down and left as it was is sent back where the only reason a return kept for it is one it was
    // asked with. Fails where a kept reason passes for a new one.
    #[tokio::test]
    async fn a_kept_reason_already_asked_with_is_nothing_new_for_a_change_turned_down() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let first = left(
            &repo,
            &place,
            &Work::default(),
            &[("AGENTS.md", "The guide must say it.")],
        )
        .await;
        let mut work = asked_with(first.asks.clone().expect("asked"), Some(options().1));
        round_kept(&mut work, &first);
        let later = left(&repo, &place, &work, &[]).await;
        assert_eq!(later.refused, ["AGENTS.md"]);
    }

    /// The reason of the guide the tests' rounds give.
    fn every_reason_of_the_guide() -> [(&'static str, &'static str); 1] {
        [("AGENTS.md", "The guide must say it.")]
    }

    /// What the question says of a file turned down before, asked then with this reason.
    fn was_turned_down(why: &str) -> String {
        fill(&words().refused_before, &[("why", why)])
    }

    // A new reason asks the owner again, saying it was turned down and why it was asked then; so does another change,
    // which needs a reason of its own, and says nothing of the earlier refusal.
    #[tokio::test]
    async fn a_change_turned_down_is_asked_again_with_a_new_reason_or_another_change() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let turned_down = asked_with(question(&repo, &place, &Work::default()).await, Some(options().1));
        let new = because(&[("AGENTS.md", "A check now reads the line.")]);
        let anew = found(&repo, &place, &turned_down, &new).await.unwrap();
        let Some(Question::Asked { ask, reasons, .. }) = &anew.asks else {
            panic!("a new reason is not asked: {anew:?}");
        };
        assert_eq!(reasons, &new);
        assert!(ask.contains(&was_turned_down("The guide must say it.")), "{ask}");
        // Asked again and not yet answered, the question stands with that reason: a later round that says none asks
        // nothing, withdraws nothing and is not sent back, whichever cell's it is.
        let first = question(&repo, &place, &Work::default()).await;
        let asked_again = anew.asks.clone().expect("a question is asked");
        let waiting = asked_in_turn(&[(first, Some(options().1)), (asked_again, None)]);
        for answers_here in [true, false] {
            let later = found_at(&repo, &place, &waiting, (&BTreeMap::new(), answers_here)).await;
            assert_eq!(later, Ok(Looked::default()), "{answers_here}");
        }
        commits(&place.dir, "AGENTS.md", "Other rules.\n");
        let unsaid = found(&repo, &place, &turned_down, &BTreeMap::new()).await.unwrap();
        assert_eq!(
            (unsaid.unexplained, unsaid.refused),
            (vec!["AGENTS.md".to_string()], vec![])
        );
        let changed = found(&repo, &place, &turned_down, &new).await.unwrap();
        let Some(Question::Asked { ask, .. }) = &changed.asks else {
            panic!("another change is not asked: {changed:?}");
        };
        assert!(!ask.contains("turned down"), "{ask}");
    }

    // A file turned down is left out of what is asked while another not let merge is asked about, and the check holds
    // both; the cell the answer runs is sent back for the one and the other together.
    #[tokio::test]
    async fn a_file_turned_down_is_left_out_of_what_is_asked_of_another_and_the_check_holds_both() {
        let (repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let turned_down = asked_with(question(&repo, &place, &Work::default()).await, Some(options().1));
        commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
        let both = found(&repo, &place, &turned_down, &BTreeMap::new()).await.unwrap();
        assert_eq!(both.unexplained, ["flow/cell.toml"]);
        assert_eq!(both.refused, ["AGENTS.md"]);
        let other = because(&[("flow/cell.toml", "The flow needs the cell.")]);
        let elsewhere = found_at(&repo, &place, &turned_down, (&other, false)).await.unwrap();
        let asked = elsewhere.asks.expect("the other file is asked");
        assert_eq!(files_of(&asked), ["flow/cell.toml"]);
        assert_eq!(holds(&place, &turned_down).await, ["AGENTS.md", "flow/cell.toml"]);
    }

    // A writer that stopped applying never gave a reason: the list is not written while the owner has not answered, and
    // once the owner lets the change merge it says no reason was given, so that the review and the check can go on.
    // Fails where an unanswered change is listed with no reason, or an approved one holds the list for ever.
    #[tokio::test]
    async fn a_change_let_merge_with_no_reason_is_listed_as_having_none() {
        let (repo, place) = started().await;
        let (merges, _) = options();
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let mut asked = question(&repo, &place, &Work::default()).await;
        if let Question::Asked { reasons, .. } = &mut asked {
            reasons.clear();
        }
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let listed = |work: Work| {
            let place = &place;
            let head = &head;
            async move {
                let mut lists =
                    crate::reasons::Lists::of(&crate::reasons::tests::flow(), &work, crate::reasons::tests::paths());
                lists
                    .read(place, ("refs/heads/main", Default::default()), head, true)
                    .await
                    .unwrap()
            }
        };
        // A record from before returns kept protected reasons holds one in the owner's question alone, and the next new
        // head lists it, with no answer yet.
        let mut told = asked.clone();
        if let Question::Asked { reasons, .. } = &mut told {
            reasons.insert("AGENTS.md".to_string(), "The owner was told this.".to_string());
        }
        let kept = listed(asked_with(told, None)).await;
        assert_eq!(
            kept.first().map(|(_, text)| text.as_str()),
            Some("`AGENTS.md`: The owner was told this.")
        );
        // A correction after the yes is kept with the change the owner approved.
        let approved = asked_with(asked.clone(), Some(merges));
        let corrected = because(&[("AGENTS.md", "The corrected reason.")]);
        let looked = found(&repo, &place, &approved, &corrected).await.unwrap();
        assert!(looked.asks.is_none(), "the yes stands: {:?}", looked.asks);
        assert_eq!(
            looked.reasons["AGENTS.md"].why.as_deref(),
            Some("The corrected reason.")
        );
        assert_eq!(listed(asked_with(asked.clone(), None)).await, Vec::new());
        let written = listed(asked_with(asked, Some(merges))).await;
        assert_eq!(written.len(), 1, "{written:?}");
        assert_eq!(written[0].1, "`AGENTS.md`: No reason was given for this change.");
    }

    // Main changing the line next to the work's change makes a conflict the work resolves: the change is asked about
    // again. The telling, asked about in two versions, is compared with main's file once, whatever the comparison says.
    #[tokio::test]
    async fn main_changing_the_line_beside_the_works_change_asks_again() {
        let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(6, "six")]));
        let asked = question(&repo, &place, &Work::default()).await;
        let work = asked_in_turn(&[(asked.clone(), None), (asked, Some(options().0))]);
        commits(&repo.project.repo, "flow/cell.toml", &lines_with(&[(7, "seven")]));
        let (merged, said) = git::tests::tried(&place.dir, &["merge", "--no-edit", "main"]);
        assert!(!merged, "the lines beside each other conflict: {said}");
        commits(&place.dir, "flow/cell.toml", &lines_with(&[(6, "six"), (7, "seven")]));
        let mut change = change_at(&place, "main", &place.reference(), &paths()).await.unwrap();
        let words = words();
        let comparing = carry(&place, &work, &words, &mut change);
        let (carried, starts) = git::tests::starts::counted(&repo, comparing).await;
        carried.unwrap();
        git::tests::starts::made(&starts, &[("git read", 1)]);
        assert_eq!(holds(&place, &work).await, ["flow/cell.toml"]);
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
        let none = found(&repo, &place, &work, &BTreeMap::new()).await.unwrap();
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
            found(&repo, &place, &both, &BTreeMap::new()).await,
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
        let mut asked = found(&repo, &place, &Work::default(), &said)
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

    /// What the engine finds as a round ends in a project that protects the guide and the workflows, and declares the
    /// workflows whose names begin `tmp-` temporary.
    async fn found_with_temporary(repo: &Repo, place: &Place, work: &Work, given: &BTreeMap<String, String>) -> Looked {
        let paths = ["AGENTS.md".to_string(), ".github/workflows/".to_string()];
        let temporary = [".github/workflows/tmp-*".to_string()];
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await
        .unwrap();
        let of = (&paths[..], &temporary[..], None);
        look(
            place,
            Some(&base),
            of,
            Asked::alone(&words()),
            work,
            (given, true),
            None,
        )
        .await
        .unwrap()
    }

    const TRIAL: &str = ".github/workflows/tmp-trial.yml";

    #[tokio::test]
    async fn a_temporary_file_added_or_changed_asks_nothing_and_needs_no_reason() {
        let (repo, place) = started().await;
        for text in ["on: push\n", "on: workflow_dispatch\n"] {
            commits(&place.dir, TRIAL, text);
            let looked = found_with_temporary(&repo, &place, &Work::default(), &BTreeMap::new()).await;
            assert_eq!(
                (looked.asks, looked.unexplained, looked.refused),
                (None, vec![], vec![]),
                "{text}"
            );
        }
    }

    #[tokio::test]
    async fn only_the_files_that_are_not_temporary_are_asked_about_beside_temporary_ones() {
        let (repo, place) = started().await;
        let others = [
            ".github/workflows/ci.yml",
            ".github/workflows/tmp-dir/deep.yml",
            "AGENTS.md",
        ];
        commits(&place.dir, TRIAL, "on: push\n");
        for other in others {
            commits(&place.dir, other, "on: push\n");
        }
        let looked = found_with_temporary(&repo, &place, &Work::default(), &BTreeMap::new()).await;
        assert_eq!(looked.unexplained, others);
        let said = because(&others.map(|path| (path, "It must.")));
        let asked = found_with_temporary(&repo, &place, &Work::default(), &said).await.asks;
        assert_eq!(files_of(&asked.expect("the others are asked")), others);
    }

    #[tokio::test]
    async fn deleting_a_temporary_file_main_holds_is_asked_as_any_change() {
        let (repo, place) = started_on(TRIAL, "on: push\n").await;
        run(&place.dir, &["rm", "-q", TRIAL]);
        run(&place.dir, &["commit", "-q", "-m", "Remove the trial"]);
        let looked = found_with_temporary(&repo, &place, &Work::default(), &BTreeMap::new()).await;
        assert_eq!(looked.unexplained, [TRIAL]);
    }

    #[tokio::test]
    async fn an_unanswered_question_about_a_file_now_temporary_is_withdrawn() {
        let (repo, place) = started().await;
        commits(&place.dir, ".github/workflows/tmp-trial.yml", "on: push\n");
        let paths = vec![".github/workflows/".to_string()];
        let head = place.reference();
        let change = change_at(&place, "main", &head, &paths).await.unwrap();
        let asked = asking(&Work::default(), &words(), &change, &BTreeMap::new(), &Notes::new()).unwrap();
        let work = asked_with(asked, None);
        let looked = found_with_temporary(&repo, &place, &work, &BTreeMap::new()).await;
        assert!(
            matches!(&looked.asks, Some(Question::Withdrawn { .. })),
            "{:?}",
            looked.asks
        );
    }

    #[tokio::test]
    async fn a_project_that_protects_no_path_asks_nothing() {
        let (_repo, place) = started().await;
        commits(&place.dir, "AGENTS.md", "Rules.\n");
        let asked = look(
            &place,
            None,
            (&[], &[], None),
            Asked::alone(&words()),
            &Work::default(),
            (&BTreeMap::new(), true),
            None,
        )
        .await;
        assert_eq!(asked, Ok(Looked::default()));
    }

    #[tokio::test]
    async fn an_external_diff_allowed_by_the_project_is_still_not_run() {
        let (repo, place) = started().await;
        repo.project.allowed.set(vec!["diff.external".to_string()]);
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
        let asked = found(&repo, &place, &Work::default(), &said).await.unwrap().asks;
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
        crate::acts::asks().protected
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
        let Some(Question::Asked { ask, .. }) = asking(&Work::default(), &real_words(), &change, &given, &Notes::new())
        else {
            panic!("the change is asked");
        };
        let expected = include_str!("../tests/fixtures/protected-question.txt");
        assert_eq!(ask, expected);
    }
}
