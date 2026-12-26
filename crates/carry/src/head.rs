//! The work's head, as the data of the source [`HEAD`]: the head of the work's branch without the merges on top of it
//! that bring only main's code, read in the step that reads the design tree (`crate::branch`). A merge brings only
//! main's code where one of its parents is on main and its tree is the tree git makes of a clean merge of its two
//! parents, as `git merge-tree` computes it with the attributes of the parent on main, whoever made it and whatever its
//! words; so a merge of the engine's that an agent amended to slip in a change of its own is the work's, and moves the
//! head. A version is the commit; between two versions a round is given the command that shows what the work itself
//! changed, without main's code ([`between`]), the diff from the base it chooses ([`base_from`]). With each version a round is
//! given the command that shows the whole change from the main the head holds ([`whole`]), which does not depend on
//! what branch of the repository is called main: the head's record holds only the commit, which the check, the page and
//! the tool `version` read, so the command is worked out as the round is filled. Each new version is kept under a
//! reference of the engine's own as it is read ([`keep`]).
//!
//! What main's part of a commit is, wherever the engine compares a branch with main, is one rule ([`held`]). A commit
//! may hold several commits of main none of which holds another, as a branch does that merged another work's branch
//! before main did and also took in what main brought beside it. The main it holds is then the merge of them all, a
//! commit of no branch made for the comparison, as git merges its bases of a recursive merge; a path they conflict in
//! keeps the markers. One of them alone would show what the others brought as the commit's own change.

use std::collections::BTreeSet;
use std::path::Path;

use crate::git::{self, Place, With};
use crate::programs::Git;
use crate::settings::{Identity, Project};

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

/// The branch of the place as it stands: the commit a round of it is handed, merges of main on top included.
pub(crate) async fn tip(place: &Place) -> Result<String, String> {
    let names = [format!("{}^{{commit}}", place.reference())];
    let found = git::objects(&place.dir, &names).await?;
    let Some(Some(branch)) = found.into_iter().next() else {
        return Err(format!("{} names no commit", place.reference()));
    };
    Ok(branch)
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

/// The latest commits of main the commit holds, none of them holding another, in the order of their ids; none where it
/// shares no history with main.
async fn latest_of_main(dir: &Path, main: &str, commit: &str) -> Result<Vec<String>, String> {
    let said = git::said(Git::Read, dir, &["merge-base", "--all", main, commit]).await?;
    match said.code {
        Some(0) => {
            let mut found: Vec<String> = said.out.lines().map(str::to_string).collect();
            found.sort();
            Ok(found)
        }
        Some(1) => Ok(Vec::new()),
        _ => Err(format!("git merge-base --all {main} {commit} failed: {}", said.err)),
    }
}

/// The commit that holds `tree` with `one` and `other` for its parents, which no branch holds: by the identity and dated
/// at the start of 1970, so that the same two give the same commit each time.
async fn joined(dir: &Path, identity: &Identity, tree: &str, (one, other): (&str, &str)) -> Result<String, String> {
    let mut with = With::by(identity);
    for date in ["GIT_AUTHOR_DATE", "GIT_COMMITTER_DATE"] {
        with.env.push((date.to_string(), "@0 +0000".to_string()));
    }
    let args = [
        "commit-tree",
        tree,
        "-p",
        one,
        "-p",
        other,
        "-m",
        "The commits of main a branch holds, merged to compare with",
    ];
    git::git_with(Git::Change, dir, &with, &args).await
}

/// The one commit of these commits of main: the only one, or the merge of them all; none where there is none.
async fn as_one(dir: &Path, identity: &Identity, mains: &[String]) -> Result<Option<String>, String> {
    let Some((first, rest)) = mains.split_first() else {
        return Ok(None);
    };
    let mut one = first.clone();
    for next in rest {
        let tree = merged(dir, &one, next, next).await?.tree;
        one = joined(dir, identity, &tree, (&one, next)).await?;
    }
    Ok(Some(one))
}

/// The main the commit holds, which the whole change of a head is taken from ([`whole`]): the latest commit of main it
/// holds, or where it holds several none of which holds another, their merge. A work's branch always shares history
/// with main, so a commit that shares none is no commit of a work's: it is an error. Merging several runs the merge
/// drivers the repository's configuration names, so the caller has refused that first ([`git::configuration`]); one
/// that has not asks [`held_in_checkout`].
pub(crate) async fn held(dir: &Path, main: &str, commit: &str, identity: &Identity) -> Result<String, String> {
    let mains = latest_of_main(dir, main, commit).await?;
    one_held(dir, commit, identity, &mains).await
}

/// The main the commit holds, as [`held`] gives it, worked out in the project's own checkout for no work, as for its
/// page: where there are several to merge, the repository's configuration is refused first.
pub(crate) async fn held_in_checkout(project: &Project, main: &str, commit: &str) -> Result<String, String> {
    let mains = latest_of_main(&project.repo, main, commit).await?;
    if mains.len() > 1 {
        git::repository_configuration(project).await?;
    }
    one_held(&project.repo, commit, &project.identity.get(), &mains).await
}

async fn one_held(dir: &Path, commit: &str, identity: &Identity, mains: &[String]) -> Result<String, String> {
    (as_one(dir, identity, mains).await?).ok_or_else(|| format!("the commit {commit} shares no history with main"))
}

/// What a round that was handed a commit ought to have left of every file it may not change: that commit, with what
/// main brought that the round took in.
#[derive(Debug)]
pub(crate) struct WithMain {
    /// The tree of the commit handed, merged with each commit of main it did not hold; its own where there is none.
    pub(crate) tree: String,
    /// The commits of main the round took in.
    pub(crate) brought: Vec<String>,
    /// The paths in which those conflict with what was handed, of which `tree` holds no content anyone would give; none
    /// where no merge conflicts, and empty where git says one does and names no path.
    pub(crate) conflicted: Option<BTreeSet<String>>,
}

/// The commit `handed` to a round, with the commits of main that the branch's head `now` holds and it does not merged
/// into it, one after another. Main's part of `handed` is in it already, so nothing of main is taken for the round's.
pub(crate) async fn with_main(
    dir: &Path,
    main: &str,
    (handed, now): (&str, &str),
    identity: &Identity,
) -> Result<WithMain, String> {
    let mut brought = Vec::new();
    for found in latest_of_main(dir, main, now).await? {
        if !under(dir, &found, handed).await? {
            brought.push(found);
        }
    }
    let mut with = WithMain {
        tree: handed.to_string(),
        brought: Vec::new(),
        conflicted: None,
    };
    let mut one = handed.to_string();
    for (n, next) in brought.iter().enumerate() {
        let merged = merged(dir, &one, next, next).await?;
        if let Some(paths) = merged.conflicted {
            with.conflicted.get_or_insert_default().extend(paths);
        }
        with.tree = merged.tree;
        if n + 1 < brought.len() {
            one = joined(dir, identity, &with.tree, (&one, next)).await?;
        }
    }
    with.brought = brought;
    Ok(with)
}

/// What the diff that shows what the work itself changed from its head `was` to its head `now`, without main's code, is
/// taken from, `held` being the main `now` holds ([`held`]): where `was` held that main, `was`; where `now` holds a later
/// main, the tree git makes of a clean merge of `was` with that main; and where the two cannot be compared so, as where
/// `was` does not merge with that main without a conflict or `now` holds an older main than `was`, the main `now`
/// holds.
pub(crate) async fn base_from(
    dir: &Path,
    main: &str,
    was: &str,
    held: &str,
    identity: &Identity,
) -> Result<String, String> {
    let before = latest_of_main(dir, main, was).await?;
    if as_one(dir, identity, &before).await?.as_deref() == Some(held) {
        return Ok(was.to_string());
    }
    // `now` holds a later main than `was` where it holds every commit of main `was` does: the merge of several is a
    // commit of no branch, which no later one holds.
    let mut later = !before.is_empty();
    for found in &before {
        later = later && under(dir, found, held).await?;
    }
    if !later {
        return Ok(held.to_string());
    }
    let merged = merged(dir, was, held, held).await?;
    Ok(match merged.conflicted {
        None => merged.tree,
        Some(_) => held.to_string(),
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
    identity: &Identity,
) -> Result<String, String> {
    let base = base_from(dir, main, was, held, identity).await?;
    Ok(shown(command, &base, now))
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
