//! The work's head, as the data of the source [`HEAD`]: the head of the work's branch without the merges on top of it
//! that bring only main's code, read in the step that reads the design tree (`crate::branch`). A merge brings only
//! main's code where one of its parents is on main and its tree is the tree git makes of a clean merge of its two
//! parents, as `git merge-tree` computes it with the attributes of the parent on main, whoever made it and whatever its
//! words; so a merge of the engine's that an agent amended to slip in a change of its own is the work's, and moves the
//! head. A version is the commit; between two versions a round is given the command that shows what the work itself
//! changed, without main's code ([`between`]), the diff from the base it chooses ([`base`]), whose files the look at
//! the run of a line that changes only the project's tests takes too (`crate::tests_only`). With each version a round is
//! given the command that shows the whole change from the main the head holds ([`whole`]), which does not depend on
//! what branch of the repository is called main: the head's record holds only the commit, which the check, the page and
//! the tool `version` read, so the command is worked out as the round is filled. Each new version is kept under a
//! reference of the engine's own as it is read ([`keep`]).

use std::path::Path;

use crate::git::{self, Place};
use crate::programs::Git;

/// The source outside the work that writes the block of the work's head.
pub const HEAD: &str = "head";

/// The work's head on the branch of the place, main being where the reference `main` holds it: the branch's head, and
/// below it, through each merge on top of it that brings only main's code ([`brings_only_mains`]), the parent on the
/// work's side; or the first commit on main it comes to, a branch that holds no change of its own. Said with whether it
/// is such a commit. The branch's head is `head`, as the read of the branch found it in the worktree `dir`.
pub(crate) async fn at(dir: &Path, head: String, main: &str) -> Result<(String, bool), String> {
    let mut at = head;
    loop {
        if under(dir, &at, main).await? {
            return Ok((at, true));
        }
        match brings_only_mains(dir, main, &at).await? {
            Some(side) => at = side,
            None => return Ok((at, false)),
        }
    }
}

/// The work's head as the branch of the place stands now, main being where the reference `main` holds it; none where the
/// branch holds no change of its own. The branch is read as it is, whatever the records hold of the head: while a cell
/// that may change the work waits for results, no read of another cell writes a version of it. The repository's
/// configuration is refused first by whoever asks, as the read of a merge works out runs its merge drivers.
pub(crate) async fn now(place: &Place, main: &str) -> Result<Option<String>, String> {
    let names = [format!("{}^{{commit}}", place.reference())];
    let found = git::objects(&place.dir, &names).await?;
    let Some(Some(branch)) = found.into_iter().next() else {
        return Err(format!("{} names no commit", place.reference()));
    };
    let (head, on_main) = at(&place.dir, branch, main).await?;
    Ok((!on_main).then_some(head))
}

/// The content of the work's new version of its head after `last`, the latest there is: the work's head, where it is not
/// what `last` says; none where it is, or where there is no version yet and the branch holds no change of its own, the
/// head being a commit on main, as a work's branch is as it starts. The branch's head is `head`, as [`at`] takes it.
pub(crate) async fn read(dir: &Path, head: String, main: &str, last: Option<&str>) -> Result<Option<String>, String> {
    let (head, on_main) = at(dir, head, main).await?;
    let new = match last {
        Some(last) => last != head,
        None => !on_main,
    };
    Ok(new.then_some(head))
}

/// The reference of the engine's own the work's latest head is kept under, beside the work's branch and named after
/// it: no branch, so that nobody's look at the branches lists it, and git collects no commit it holds.
pub(crate) fn kept(place: &Place) -> String {
    format!("refs/wf-agents/{}", place.branch)
}

/// Keeps the head, a new version of the work's head, under the work's reference ([`kept`]), as it is read: what the
/// work committed outlives its worktree and its branch, which a person or the host may take away.
pub(crate) async fn keep(place: &Place, head: &str) -> Result<(), String> {
    git::git(Git::Change, &place.dir, &["update-ref", &kept(place), head]).await?;
    Ok(())
}

/// Whether the commit is `of`, or under it: on main, where `of` is main.
async fn under(dir: &Path, commit: &str, of: &str) -> Result<bool, String> {
    let said = git::said(Git::Read, dir, &["merge-base", "--is-ancestor", commit, of]).await?;
    match said.code {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(format!(
            "git merge-base --is-ancestor {commit} {of} failed: {}",
            said.err
        )),
    }
}

/// Whether `tip` is `head` with nothing on top of it but merges that bring only main's code ([`brings_only_mains`]):
/// a branch now at `tip` then holds the work `head` holds. A commit of main is walked through too, as the tip of a
/// branch that has landed is one; the walk ends where `head` is no longer under the commit, so that it does not go on
/// down main's own history. Where the two are one commit, git is not started.
pub(crate) async fn only_mains_above(dir: &Path, main: &str, head: &str, tip: &str) -> Result<bool, String> {
    let mut at = tip.to_string();
    while at != head {
        if !under(dir, head, &at).await? {
            return Ok(false);
        }
        match brings_only_mains(dir, main, &at).await? {
            Some(side) => at = side,
            None => return Ok(false),
        }
    }
    Ok(true)
}

/// The parent on the work's side of the commit, where the commit is a merge that brings only main's code: it has two
/// parents, one of them on main, and its tree is the one git makes of a clean merge of the two with the attributes of
/// the parent on main; the other parent is the work's side, the first where the second is on main. None where the
/// commit is no such merge.
pub(crate) async fn brings_only_mains(dir: &Path, main: &str, commit: &str) -> Result<Option<String>, String> {
    let parents = git::git(Git::Read, dir, &["log", "-1", "--format=%P", commit]).await?;
    let parents: Vec<&str> = parents.split_whitespace().collect();
    let [first, second] = parents.as_slice() else {
        return Ok(None);
    };
    let (side, on_main) = if under(dir, second, main).await? {
        (first, second)
    } else if under(dir, first, main).await? {
        (second, first)
    } else {
        return Ok(None);
    };
    Ok(clean(dir, commit, first, second, on_main)
        .await?
        .then(|| side.to_string()))
}

/// Whether the merge's tree is the tree git makes of a clean merge of these, its two parents, with the attributes of
/// `on_main`, the parent on main.
pub(crate) async fn clean(dir: &Path, merge: &str, first: &str, second: &str, on_main: &str) -> Result<bool, String> {
    let merged = merged(dir, first, second, on_main).await?;
    if merged.conflicted.is_some() {
        return Ok(false);
    }
    let tree = git::git(Git::Read, dir, &["rev-parse", "--verify", &format!("{merge}^{{tree}}")]).await?;
    Ok(merged.tree == tree)
}

/// What git makes of a merge of two commits.
struct Merged {
    /// The tree of the merge, written into the repository's objects. Of each path that did not conflict it holds what
    /// the merge gives.
    tree: String,
    /// The paths in conflict; none where the merge is clean. Git may say that a merge conflicts and name no path.
    conflicted: Option<Vec<String>>,
}

/// What git makes of a merge of the two commits, with the attributes of `main`, the one of them on main, as the engine
/// merges main in ([`git::attributes_of`]).
async fn merged(dir: &Path, one: &str, other: &str, main: &str) -> Result<Merged, String> {
    let attributes = git::attributes_of(main);
    let said = git::said(
        Git::Read,
        dir,
        &[
            attributes.as_str(),
            "merge-tree",
            "--write-tree",
            "--name-only",
            "--no-messages",
            "-z",
            one,
            other,
        ],
    )
    .await?;
    if !matches!(said.code, Some(0 | 1)) {
        return Err(format!(
            "git {attributes} merge-tree --write-tree {one} {other} failed: {}",
            said.err
        ));
    }
    // The tree, then each path in conflict.
    let mut parts = said.out.split('\0').filter(|part| !part.is_empty()).map(str::to_string);
    let tree = (parts.next()).ok_or_else(|| format!("git merge-tree said no tree for {one} and {other}"))?;
    Ok(Merged {
        tree,
        conflicted: (said.code == Some(1)).then(|| parts.collect()),
    })
}

/// The latest commit of main the commit holds; none where it shares no history with main.
async fn held_main(dir: &Path, main: &str, commit: &str) -> Result<Option<String>, String> {
    let said = git::said(Git::Read, dir, &["merge-base", main, commit]).await?;
    match said.code {
        Some(0) => Ok(Some(said.out)),
        Some(1) => Ok(None),
        _ => Err(format!("git merge-base {main} {commit} failed: {}", said.err)),
    }
}

/// The latest commit of main the commit holds, which the whole change of a head is taken from ([`whole`]). A work's
/// branch always shares history with main, so a commit that shares none is no commit of a work's: it is an error.
pub(crate) async fn held(dir: &Path, main: &str, commit: &str) -> Result<String, String> {
    held_main(dir, main, commit)
        .await?
        .ok_or_else(|| format!("the commit {commit} shares no history with {main}"))
}

/// What the diff to the work's head `now` that shows what the work itself changed since its head `was` is taken from
/// ([`base`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Base {
    /// `was`, or the tree git makes of a clean merge of `was` with the later main `now` holds: the diff from it to
    /// `now` is what the work itself changed between the two, without main's code.
    Work(String),
    /// `was` conflicts with the later main `now` holds: the diff from that `main` to `now` is the whole change against
    /// main. Of each path not in `paths`, those in conflict, `tree` holds what the merge of the two gives.
    Conflicted {
        main: String,
        tree: String,
        paths: Vec<String>,
    },
    /// The main `now` holds, where the two cannot be compared so: the diff from it to `now` is the whole change
    /// against main.
    Main(String),
}

impl Base {
    /// The commit or the tree the diff is taken from.
    pub(crate) fn taken_from(&self) -> &str {
        match self {
            Base::Work(from) | Base::Main(from) | Base::Conflicted { main: from, .. } => from,
        }
    }
}

/// What the diff that shows what the work itself changed from its head `was` to its head `now`, without main's code, is
/// taken from ([`base_from`]), the main `now` holds being worked out.
pub(crate) async fn base(dir: &Path, main: &str, was: &str, now: &str) -> Result<Base, String> {
    base_from(dir, main, was, &held(dir, main, now).await?).await
}

/// What the diff that shows what the work itself changed from its head `was` to its head `now`, without main's code, is
/// taken from, `held` being the main `now` holds ([`held`]): where `was` held that main, `was`; where `now` holds a later
/// main, the tree git makes of a clean merge of `was` with that main; and where the two cannot be compared so, as where
/// `was` does not merge with that main without a conflict or `now` holds an older main than `was`, the main `now`
/// holds. A conflict is said with what the merge gives of the other paths.
pub(crate) async fn base_from(dir: &Path, main: &str, was: &str, held: &str) -> Result<Base, String> {
    let held_before = held_main(dir, main, was).await?;
    if held_before.as_deref() == Some(held) {
        return Ok(Base::Work(was.to_string()));
    }
    let later = match &held_before {
        Some(before) => under(dir, before, held).await?,
        None => false,
    };
    if !later {
        return Ok(Base::Main(held.to_string()));
    }
    let merged = merged(dir, was, held, held).await?;
    Ok(match merged.conflicted {
        None => Base::Work(merged.tree),
        Some(paths) => Base::Conflicted {
            main: held.to_string(),
            tree: merged.tree,
            paths,
        },
    })
}

/// The command that shows what the work itself changed from its head `was` to its head `now`, without main's code: the
/// diff from its [`base_from`] to `now`, the whole change against main where the two cannot be compared so. `held` is the
/// main `now` holds ([`held`]). `command` is the words the flows give the command in, `{from}` and `{to}` filled.
pub(crate) async fn between(
    dir: &Path,
    main: &str,
    (was, now): (&str, &str),
    (held, command): (&str, &str),
) -> Result<String, String> {
    let base = base_from(dir, main, was, held).await?;
    Ok(shown(command, base.taken_from(), now))
}

/// The command that shows the whole change of the work's head `now` against main: the diff from the main it holds,
/// `held` ([`held`]), to `now`, in the words `command` gives it. It names commits, so it reads the same wherever the
/// repository's own main branch stands.
pub(crate) fn whole(command: &str, held: &str, now: &str) -> String {
    shown(command, held, now)
}

/// The command's words with the commit it starts at and the one it ends at filled in.
fn shown(command: &str, from: &str, to: &str) -> String {
    flow::agents::fill(command, &[("from", from), ("to", to)])
}

#[cfg(test)]
mod tests;
