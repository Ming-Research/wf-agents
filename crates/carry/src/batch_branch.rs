//! The branch of a batch, read and written by the rules the agents get (`flow/agents/rules/batch.md`): first one merge
//! for each work, then the repairs and the merges of a main that moved. The branch itself lands, so Git alone says what
//! each commit is for.
//!
//! No repair may touch a protected, temporary or expected file. A merge may join the lines of the two sides there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use driver::mq::{Later, Member, Parts, Resolved, Step};
use store::{ItemNumber, WorkNumber};

use crate::git::{self, Merged, Place};
use crate::programs::Git;

/// The subject of a work's merge, as the rules write it.
const MERGE: &str = "Merge W<work> (Item: <item>): <title>";
/// The subject of a merge of main, as the rules write it.
const MAIN: &str = "Merge main at <commit>";
/// The start of the line of a repair that names the works it touches, as the rules write it. The commits' own line
/// `Work:` would replace one that begins with that word.
const TOUCHES: &str = "Touches: ";

pub(crate) fn subject(member: &Member, title: &str) -> String {
    MERGE
        .replace("W<work>", &WorkNumber(member.work).to_string())
        .replace("<item>", &ItemNumber(member.item).0.to_string())
        .replace("<title>", title)
}

pub(crate) fn main_subject(commit: &str) -> String {
    MAIN.replace("<commit>", commit)
}

/// The works a repair names, or `main`.
pub(crate) fn touches(message: &str) -> Vec<&str> {
    let line = message.lines().rev().find_map(|line| line.strip_prefix(TOUCHES));
    // default: a message with no such line names nothing, which the form refuses.
    line.unwrap_or("").split_whitespace().collect()
}

pub(crate) struct Commit {
    pub id: String,
    pub parents: Vec<String>,
    pub message: String,
}

/// The commits Git lists for these arguments.
pub(crate) async fn commits(dir: &Path, which: &[&str]) -> Result<Vec<Commit>, String> {
    let mut args = vec!["log", "--format=%H%x00%P%x00%B%x00"];
    args.extend(which);
    let said = git::git(Git::Read, dir, &args).await?;
    let mut fields = said.split('\0');
    let mut found = Vec::new();
    while let (Some(id), Some(parents), Some(message)) = (fields.next(), fields.next(), fields.next()) {
        found.push(Commit {
            id: id.trim().to_owned(),
            parents: parents.split_whitespace().map(str::to_owned).collect(),
            message: message.trim_end().to_owned(),
        });
    }
    Ok(found)
}

/// One merge of the mender's, with the commit before it.
pub(crate) struct Merge {
    pub before: String,
    pub commit: String,
    pub resolved: Resolved,
}

/// What the mender put on the branch.
pub(crate) struct Mended {
    pub merges: Vec<Merge>,
    pub steps: Vec<Step>,
    pub later: Vec<Later>,
    /// Which merge asked for is not made yet, in words. Only an open question lets the mender leave one.
    pub missing: Option<String>,
}

/// Reads what the mender put on the tip of `parts`, or says which rule it breaks. `works` are those of the batch.
pub(crate) async fn read(
    place: &Place,
    parts: &Parts,
    after: &str,
    works: &[Member],
) -> Result<Result<Mended, String>, String> {
    let tip = &parts.tip;
    let range = format!("{tip}..{after}");
    let mut made = commits(&place.dir, &["--first-parent", "--reverse", &range])
        .await?
        .into_iter();
    let (mut merges, mut steps, mut later) = (Vec::new(), Vec::new(), Vec::new());
    let mut before = tip.to_owned();
    let mut missing = None;
    let left = parts.left.iter().map(|m| (m.head.as_str(), Some(m)));
    for (head, member) in left.chain(parts.takes.as_deref().map(|head| (head, None))) {
        let (start, whole) = match member {
            Some(member) => (subject(member, ""), subject(member, "<title>")),
            None => (main_subject(head), main_subject(head)),
        };
        let next = made.next();
        let none = next.is_none();
        let commit = match next {
            Some(c)
                if c.parents == [before.as_str(), head]
                    && c.message
                        .lines()
                        .next()
                        .and_then(|line| line.strip_prefix(&start))
                        .is_some_and(|title| title.trim().is_empty() == member.is_none()) =>
            {
                c
            }
            _ => {
                let why = format!(
                    "The next commit after {before} must be the merge of {head}, with the subject {whole}. Make every \
                     merge asked for in the order given, and only then commit repairs."
                );
                if none {
                    missing = Some(why);
                    break;
                }
                return Ok(Err(why));
            }
        };
        let (tree, sides) = match git::merge_onto(&place.dir, &before, head).await? {
            Merged::Clean(tree) => (tree, String::new()),
            Merged::Conflict(found) => (found.tree, found.sides),
        };
        let files = git::entries_between(&place.dir, &tree, &commit.id).await?;
        let other: Vec<_> = {
            let conflicts: BTreeSet<_> = paths(&sides).collect();
            paths(&files).filter(|path| !conflicts.contains(path)).collect()
        };
        if !other.is_empty() {
            return Ok(Err(format!(
                "The merge {} changes files that were not in conflict. Change them in a repair commit.\n{}",
                commit.id,
                other.join("\n")
            )));
        }
        match member {
            Some(member) => steps.push(Step {
                member: member.clone(),
                commit: commit.id.clone(),
            }),
            None => later.push(Later {
                commit: commit.id.clone(),
                main: Some(head.to_owned()),
            }),
        }
        merges.push(Merge {
            resolved: Resolved {
                head: head.to_owned(),
                message: commit.message,
                sides: placed(&sides, &before),
                files: placed(&files, &before),
            },
            before: std::mem::replace(&mut before, commit.id.clone()),
            commit: commit.id,
        });
    }
    for commit in made {
        if commit.parents != [before.as_str()] {
            return Ok(Err(format!(
                "{} is no ordinary commit on {before}. A commit after the merges is a repair, and one that was handed \
                 in is never changed.",
                commit.id
            )));
        }
        let named = touches(&commit.message);
        let known = |name: &str| name == "main" || works.iter().any(|m| WorkNumber(m.work).to_string() == name);
        if named.is_empty() || !named.iter().all(|name| known(name)) {
            return Ok(Err(format!(
                "The repair {} needs the line `{TOUCHES}` with the works of this batch it touches, or main.",
                commit.id
            )));
        }
        before.clone_from(&commit.id);
        later.push(Later {
            commit: commit.id,
            main: None,
        });
    }
    if before != after {
        return Ok(Err(format!("The branch no longer stands on {tip}. Restore it.")));
    }
    Ok(Ok(Mended {
        merges,
        steps,
        later,
        missing,
    }))
}

/// The tree of the merge of the commit onto `onto`, by a resolution of the same sides where one is given, which comes
/// with it. None where the mender is to resolve it.
pub(crate) async fn tree_onto<'a>(
    repo: &Path,
    onto: &str,
    head: &str,
    resolved: &'a [Resolved],
) -> Result<Option<(String, Option<&'a Resolved>)>, String> {
    let conflict = match git::merge_onto(repo, onto, head).await? {
        Merged::Clean(tree) => return Ok(Some((tree, None))),
        Merged::Conflict(conflict) => conflict,
    };
    let sides = placed(&conflict.sides, onto);
    let known = resolved.iter().find(|one| one.head == head && one.sides == sides);
    let Some(one) = known else { return Ok(None) };
    let files = one.files.replace(ONTO, onto);
    let tree = git::tree_with(repo, &conflict.tree, &files).await?;
    Ok(Some((tree, Some(one))))
}

/// Git can name a file in conflict after the commit it was on. This stands for that commit, so that a resolution holds
/// on another one.
const ONTO: &str = "{onto}";

fn placed(lines: &str, onto: &str) -> String {
    lines.replace(onto, ONTO)
}

fn paths(lines: &str) -> impl Iterator<Item = &str> {
    lines
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .map(|(_, path)| path)
}

/// Whether the resolution is of this file.
pub(crate) fn resolves(resolved: &Resolved, path: &str) -> bool {
    paths(&resolved.sides).any(|one| one == path)
}

const REFUSED: &str = "The mend changed protected, temporary or expected files. Restore them. In a conflict \
                       only join the lines of both sides, and keep each line both hold.";

fn refused(files: &[String]) -> Option<String> {
    (!files.is_empty()).then(|| format!("{REFUSED}\n{}", files.join("\n")))
}

/// Check only what the mender added after the works. Temporary paths are among the paths the project protects. A repair
/// may join the lines anew in a file that one of these merges resolved, by the two sides of the last that did. A later
/// clean merge may have changed the file, so what stands there before the repair may stay as well.
pub(crate) async fn forbidden_repair(
    place: &Place,
    (before, after): (&str, &str),
    resolved: &[&Resolved],
    guarded: &[String],
) -> Result<Option<String>, String> {
    let mut wrong = Vec::new();
    for ((from, to), path) in crate::file_changes::raw(place, before, after, guarded).await? {
        let joined = match resolved.iter().rev().find(|one| resolves(one, &path)) {
            Some(one) => {
                let left = git::entries_between(&place.dir, before, after).await?;
                let mode = entry(&left, &path, None).map(|(mode, _)| mode);
                joins(place, one, &path, (mode, &to), Some(&from)).await?
            }
            None => false,
        };
        if !joined {
            wrong.push(path);
        }
    }
    Ok(refused(&wrong))
}

/// Check the guarded files among those the mender resolved between two commits. The rest of the merge is the work's own.
pub(crate) async fn forbidden_merge(
    place: &Place,
    (before, after): (&str, &str),
    resolved: &Resolved,
    guarded: &[String],
) -> Result<Option<String>, String> {
    let mut wrong = Vec::new();
    for ((_, to), path) in crate::file_changes::raw(place, before, after, guarded).await? {
        // default: a file the mender left as Git merged it has the mode of a side.
        let mode = entry(&resolved.files, &path, None).map(|(mode, _)| mode);
        if resolves(resolved, &path) && !joins(place, resolved, &path, (mode, &to), None).await? {
            wrong.push(path);
        }
    }
    Ok(refused(&wrong))
}

/// The mode and the object these lines give the file, at the stage where one is asked for.
fn entry(lines: &str, path: &str, stage: Option<&str>) -> Option<(String, String)> {
    lines.lines().find_map(|line| {
        let (fields, one) = line.split_once('\t')?;
        let mut fields = fields.split(' ');
        let (mode, object) = (fields.next()?, fields.next()?);
        (one == path && fields.next() == stage).then(|| (mode.to_owned(), object.to_owned()))
    })
}

/// Whether the file joins the two sides of its conflict, by its content and, where it changed, its mode. `held` is what
/// a repair found there.
async fn joins(
    place: &Place,
    resolved: &Resolved,
    path: &str,
    (mode, to): (Option<String>, &str),
    held: Option<&str>,
) -> Result<bool, String> {
    let side = |stage| entry(&resolved.sides, path, Some(stage));
    let (base, ours, theirs) = (side("1"), side("2"), side("3"));
    if to.bytes().all(|b| b == b'0') {
        return Ok(ours.is_none() || theirs.is_none());
    }
    let sides = [&ours, &theirs];
    let mode_kept = mode.is_none_or(|mode| sides.iter().any(|side| side.as_ref().is_some_and(|(m, _)| *m == mode)));
    if !mode_kept {
        return Ok(false);
    }
    if sides
        .iter()
        .any(|side| side.as_ref().is_some_and(|(_, object)| object == to))
    {
        return Ok(true);
    }
    let given: Vec<_> = [&base, &ours, &theirs]
        .into_iter()
        .flatten()
        .map(|(_, o)| o.as_str())
        .collect();
    let held = held.filter(|id| id.bytes().any(|b| b != b'0'));
    let mut ids = given.clone();
    ids.push(to);
    ids.extend(held);
    let blobs = git::original_objects(&place.dir, &ids).await?;
    let mut read = BTreeMap::new();
    for (id, blob) in ids.iter().zip(&blobs) {
        // A commit of a submodule has no lines to join.
        let Some(blob) = blob.as_ref().filter(|b| b.kind == "blob") else {
            return Ok(false);
        };
        read.insert(*id, blob.content.as_slice());
    }
    // default: a side without the file holds no lines.
    let lines = |side: &Option<(String, String)>| side.as_ref().map_or(&b""[..], |(_, id)| read[id.as_str()]);
    let held = held.map(|id| read[id]);
    Ok(joined([lines(&base), lines(&ours), lines(&theirs)], held, read[to]))
}

/// Whether every line comes from a side, as often as the sides' own additions explain, and every line both sides hold
/// is there. What a repair found there may also stay as it was.
fn joined([base, ours, theirs]: [&[u8]; 3], held: Option<&[u8]>, result: &[u8]) -> bool {
    let mut counts: BTreeMap<&[u8], [usize; 5]> = BTreeMap::new();
    // default: with no repair nothing was found there, which the counts below leave out.
    for (i, text) in [base, ours, theirs, result, held.unwrap_or(b"")]
        .into_iter()
        .enumerate()
    {
        // default: a last line without its end is a line all the same.
        let text = text.strip_suffix(b"\n").unwrap_or(text);
        for line in text.split(|b| *b == b'\n').filter(|_| !text.is_empty()) {
            counts.entry(line).or_default()[i] += 1;
        }
    }
    counts.values().all(|&[base, ours, theirs, result, found]| {
        let both = ours.min(theirs);
        let sides = both..=ours + theirs - base.min(both);
        let (least, most) = match held {
            Some(_) => (found.min(*sides.start()), found.max(*sides.end())),
            None => sides.into_inner(),
        };
        (least..=most).contains(&result)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // The engine and the agents write and read one form.
    #[test]
    fn the_rules_give_the_agents_the_form_the_engine_reads() {
        let rules = include_str!("../../../flow/agents/rules/batch.md");
        assert!(rules.contains(&format!("`{MERGE}`")));
        assert!(rules.contains(&format!("`{MAIN}`")));
        assert!(rules.contains(&format!("`{TOUCHES}W<work> ...`")));
        assert_eq!(
            touches("Fix it\n\nWhy.\n\nTouches: W1 W2\nItem: 5\nWork: W9"),
            ["W1", "W2"]
        );
    }

    // Fails where a joined list is refused, or where a line of neither side, a lost shared line or a doubled one passes.
    #[test]
    fn a_resolution_holds_the_lines_of_its_two_sides_and_no_other() {
        let of = |result: &str| joined([b"a\nb\n", b"a\nb\nc\n", b"a\nb\nd\n"], None, result.as_bytes());
        for good in ["a\nb\nc\nd\n", "a\nb\nd\nc\n", "a\nb\nc\n", "a\nb\n"] {
            assert!(of(good), "{good:?}");
        }
        for bad in [
            "a\nb\nc\nd\ne\n",
            "a\nc\nd\n",
            "a\nb\nb\nc\nd\n",
            "a\nb\n<<<<<<< x\nc\n",
            "",
        ] {
            assert!(!of(bad), "{bad:?}");
        }
        assert!(
            joined([b"", b"x\n", b"x\n"], None, b"x\nx\n"),
            "each side added the line"
        );
        // One side took the file out. Its other version may stay whole.
        assert!(joined([b"a\n", b"a\nb\n", b""], None, b"a\nb\n"));
        // A clean merge after the conflict took one line out and put another in.
        let later = |result: &[u8]| joined([b"a\nb\n", b"a\nb\nc\n", b"a\nb\nd\n"], Some(b"a\nc\ne\n"), result);
        assert!(later(b"a\nc\nd\ne\n") && !later(b"a\nc\nf\n") && !later(b"b\nc\n"));
    }
}
