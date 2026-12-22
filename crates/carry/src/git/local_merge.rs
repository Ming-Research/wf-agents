//! A local merge with no check. Git makes the merge commit in a repository of its own, away from the owner's checkout,
//! under the settings and rule files the checkout gives a merge ([`inputs`]); only the objects the merge made are given
//! to the project's repository. The commit is then put into the checkout by one update that holds the index and the
//! branch and keeps every ignored file ([`landing`]). The same update moves a checked-out branch forward to a commit that
//! is made already ([`advance`]): main in the owner's checkout, for every move the engine makes of it, and a work's
//! branch in the work's own worktree, for the commit of its lock files.
//!
//! The repository the merge is made in reads the project's objects through an alternate and writes its own. It has no
//! system or global configuration and no setting the checkout did not lend it: a worktree of the project's repository
//! would read the project's configuration, which the work's own checkout and the files Git writes into it can add to.

use std::path::{Path, PathBuf};

use flow::agents::fill;

use super::{
    Git, LIMIT, NotMerged, Place, Project, Whose, With, bytes_with, checking, command, configuration_dirs,
    fit_checkout, git, git_with, guarded_main_checkout, not_by, refused, refused_not_by, said,
};
use inputs::{Lent, Rules};
use scratch::Kind;

mod inputs;
mod landing;
mod scratch;

#[cfg(test)]
mod tests;

pub(super) use inputs::Inputs;
pub(super) use landing::Stopped;
pub(super) use scratch::{clear as clear_scratch, owned as owned_scratch};

/// The directory of the repository's own git directory that the scratch of the moves of main forward is made in, one
/// for the repository: the moves of main are made one at a time, each holding the project's repository.
const ADVANCING: &str = "wf-agents-advance";

/// The record an update leaves in the directory it is prepared in while it is not known to be done, where one stands:
/// the commit it was putting in, or none where the record cannot be read.
pub(super) fn left_record(prepared_in: &Path) -> Option<Option<String>> {
    scratch::record_of(prepared_in)
}

/// The branch a move forward moves, and where it is prepared.
pub(super) struct Moving<'a> {
    branch: &'a str,
    /// The directory the move is prepared in, where it is not the repository's one for main.
    scratch: Option<&'a Path>,
}

impl<'a> Moving<'a> {
    /// The move of main, in the owner's checkout: prepared in the repository's own git directory.
    pub(super) fn main(project: &'a Project) -> Self {
        Self {
            branch: &project.main,
            scratch: None,
        }
    }

    /// The name of the branch that moves.
    pub(super) fn branch(&self) -> &str {
        self.branch
    }

    /// The move of a work's branch, in the work's own worktree: prepared in the directory the work's own updates are
    /// prepared in, which the work's end takes away.
    pub(super) fn work(branch: &'a str, scratch: &'a Path) -> Self {
        Self {
            branch,
            scratch: Some(scratch),
        }
    }
}

/// The beginning of the name of the file the pack of the merge's new objects is written to, in the private repository's
/// git directory, which is taken away with the repository.
const PACK: &str = "wf-agents-pack";

/// Where the checkout's index is and where the repository's common git directory is, as git says them: the index an
/// update reserves, and the objects the private repository reads.
pub(super) struct Paths {
    pub(super) index: PathBuf,
    pub(super) common: PathBuf,
}

/// The repository a merge is made in.
pub(super) struct Private {
    /// Its working directory.
    dir: PathBuf,
    /// Its git directory, which holds the objects and the metadata the checkout's files are written with.
    pub(super) git_dir: PathBuf,
    /// What every command in it is given: the settings the checkout lent, and the installation's identity.
    pub(super) with: With,
}

/// A commit made or chosen, and held in a repository of its own, not yet in the checkout it is for.
pub(super) struct Prepared {
    pub(super) kind: Kind,
    /// The work's branch for a merge; empty for a move of a branch forward.
    pub(super) work: String,
    /// The commit that is put in: the merge commit, or the commit the branch moves to.
    pub(super) candidate: String,
    /// The branch the commit is put on: main for a merge.
    pub(super) branch: String,
    /// The head of the branch the commit was prepared on.
    pub(super) base: String,
    /// The checkout that holds the branch: the owner's for main, a work's own worktree for its branch.
    pub(super) checkout: PathBuf,
    /// The directories whose own configuration is refused and read again before the commit is put in.
    pub(super) dirs: Vec<PathBuf>,
    /// The directory the merge was made in.
    pub(super) scratch: PathBuf,
    pub(super) paths: Paths,
    pub(super) private: Private,
    /// The settings and files the merge was made by, held to be read again before it is put in.
    pub(super) lent: Lent,
    pub(super) rules: Rules,
}

pub(super) async fn merge_branch(
    project: &Project,
    place: &Place,
    name: &str,
    whose: Whose,
) -> Result<String, NotMerged> {
    let repo = &project.repo;
    // What an earlier update of this work's checkout left is settled first, before any retry can find the merge landed
    // or make its place: a merge that landed leaves the evidence to be let go of, one that stopped partway is said.
    scratch::settle(project, &checking(place))
        .await
        .map_err(NotMerged::refused)?;
    let mut inputs = Inputs::new(&project.main, repo);
    let main = guarded_main_checkout(project, place, Some(&mut inputs)).await?;
    let reference = place.reference();
    let head = git(Git::Read, repo, &["rev-parse", &reference]).await?;
    if said(Git::Read, repo, &["merge-base", "--is-ancestor", &head, &main])
        .await?
        .ok
    {
        // A retry finds the original merge even after later commits landed on main.
        let lines = git(Git::Read, repo, &["rev-list", "--first-parent", "--parents", &main]).await?;
        let merge = lines.lines().find_map(|line| {
            let (commit, parents) = line.split_once(' ')?;
            parents
                .split(' ')
                .skip(1)
                .any(|parent| parent == head)
                .then_some(commit)
        });
        // default: if main already contains the work's tip without a merge naming it as a parent, main is the result.
        return Ok(merge.unwrap_or(&main).to_string());
    }
    let identity = project.identity.get();
    let found = not_by(repo, &main, &head, &identity).await?;
    if let Some(why) = refused_not_by(&format!("the branch {reference}"), &found, &identity) {
        return Err(NotMerged::refused(why));
    }
    let words = fill(&project.commits.merge, &[("branch", &place.branch), ("name", name)]);
    let message = whose.ending(&project.commits, &words);
    let lent = inputs.lent().map_err(NotMerged::refused)?;
    let prepared = prepare(project, place, &main, &head, &message, lent).await?;
    let scratch = prepared.scratch.clone();
    match landing::land(project, &prepared).await {
        Ok(()) => {
            // The merge is on main. A directory that could not be taken away is said, and is taken away as the work ends.
            if let Err(why) = scratch::clear(project, &scratch).await {
                engine_log::say!("the merge landed, and the repository it was made in could not be taken away: {why}");
            }
            Ok(prepared.candidate)
        }
        Err(Stopped::Refused(why)) => match scratch::clear(project, &scratch).await {
            Ok(()) => Err(why),
            Err(cleanup) => Err(also(
                why,
                &format!("The repository used to prepare the merge could not be taken away: {cleanup}"),
            )),
        },
        // What the update left, the directory with it, stays for whoever owns the checkout to look at.
        Err(Stopped::Uncertain(why)) => Err(NotMerged::refused(why)),
    }
}

/// Moves the branch `moving` names forward from `from`, the commit the checkout `dir` holds it at, to `to`, a commit that
/// is made already and holds `from`, by the update that holds the index and the branch and keeps every ignored file
/// ([`landing`]). No merge is made, and no setting of the repository that a merge reads is read: the checkout's files
/// are written by Git's own checkout of the commit, in a repository of its own that has only the checkout's head,
/// settings and rules, so that the branch the checkout is on at the moment of the write is the one that moves, and only
/// where it is that branch at `from`. `prepared_in` is given the directory the move is prepared in, as soon as that is
/// known, whatever comes of the move.
pub(super) async fn advance(
    project: &Project,
    dir: &Path,
    moving: &Moving<'_>,
    from: &str,
    to: &str,
    prepared_in: &mut Option<PathBuf>,
) -> Result<(), Stopped> {
    let prepared = prepare_advance(project, dir, moving, from, to, prepared_in).await?;
    let scratch = prepared.scratch.clone();
    match landing::land(project, &prepared).await {
        Ok(()) => {
            // The commit is on the branch. A directory that could not be taken away is said, and is settled by the next
            // move.
            if let Err(why) = scratch::clear(project, &scratch).await {
                engine_log::say!(
                    "{} was moved, and the repository it was prepared in could not be taken away: {why}",
                    moving.branch
                );
            }
            Ok(())
        }
        Err(Stopped::Refused(why)) => match scratch::clear(project, &scratch).await {
            Ok(()) => Err(Stopped::Refused(why)),
            Err(cleanup) => Err(Stopped::Refused(also(
                why,
                &format!("The repository used to prepare the update could not be taken away: {cleanup}"),
            ))),
        },
        // What the update left, the directory with it, stays for whoever owns the checkout to look at.
        Err(uncertain) => Err(uncertain),
    }
}

/// Prepares the move of the branch forward from `from` to `to` in the checkout `dir`, as [`advance`] puts it in. The
/// configuration of the checkout is refused first, as a merge's is ([`refused`]); a checkout that is not fit is refused;
/// and a move that stopped before it was known to be done is said, not made again, until whoever owns the checkout has
/// seen to it ([`scratch::settle`]).
async fn prepare_advance(
    project: &Project,
    dir: &Path,
    moving: &Moving<'_>,
    from: &str,
    to: &str,
    prepared_in: &mut Option<PathBuf>,
) -> Result<Prepared, Stopped> {
    let branch = moving.branch;
    let refuse = |why: String| Stopped::Refused(NotMerged::refused(why));
    let paths = Paths {
        index: inputs::path_of(dir, &["rev-parse", "--path-format=absolute", "--git-path", "index"])
            .await
            .map_err(refuse)?,
        common: inputs::path_of(dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .await
            .map_err(refuse)?,
    };
    let scratch = match moving.scratch {
        Some(scratch) => scratch.to_path_buf(),
        None => paths.common.join(ADVANCING),
    };
    *prepared_in = Some(scratch.clone());
    scratch::settle(project, &scratch).await.map_err(refuse)?;
    // The checkout the branch is read in leads: it lends the settings.
    let mut dirs = vec![dir.to_path_buf()];
    if dir != project.repo {
        dirs.push(project.repo.clone());
    }
    let mut inputs = Inputs::new(branch, dir);
    refused(project, &dirs, Some(&mut inputs)).await.map_err(refuse)?;
    fit_checkout(project, dir, branch)
        .await
        .map_err(|failed| Stopped::Refused(failed.into()))?;
    let tip = git(Git::Read, dir, &["rev-parse", "HEAD"]).await.map_err(refuse)?;
    if tip != from {
        return Err(refuse(format!(
            "{branch} is at {tip}, not at {from}, where the move of it to {to} was prepared"
        )));
    }
    let ahead = said(Git::Read, dir, &["merge-base", "--is-ancestor", from, to])
        .await
        .map_err(refuse)?;
    match ahead.code {
        Some(0) => {}
        Some(1) => {
            return Err(refuse(format!(
                "{to} does not hold {from}, so {branch} cannot be moved to it"
            )));
        }
        _ => {
            return Err(refuse(format!(
                "git merge-base --is-ancestor failed in {}: {}",
                dir.display(),
                ahead.err
            )));
        }
    }
    let lent = inputs.lent().map_err(refuse)?;
    scratch::vacate_advance(project, &scratch).await.map_err(refuse)?;
    let rules = inputs::discover(dir, &lent, &paths.common, false)
        .await
        .map_err(refuse)?;
    match make_advance(project, dir, &dirs, &scratch, branch, from, to, lent, rules, paths).await {
        Ok(prepared) => Ok(prepared),
        Err(why) => Err(match scratch::clear(project, &scratch).await {
            Ok(()) => refuse(why),
            Err(cleanup) => refuse(format!(
                "{why}\nThe repository used to prepare the update could not be taken away: {cleanup}"
            )),
        }),
    }
}

/// Makes the repository a move of a branch is prepared in: it reads the project's objects, has the checkout's settings
/// and rules, and its head is the commit the checkout's files are at.
#[allow(clippy::too_many_arguments)]
async fn make_advance(
    project: &Project,
    dir: &Path,
    dirs: &[PathBuf],
    scratch: &Path,
    branch: &str,
    from: &str,
    to: &str,
    lent: Lent,
    rules: Rules,
    paths: Paths,
) -> Result<Prepared, String> {
    scratch::make(project, scratch)?;
    let identity = project.identity.get();
    // The object format is the project's, which the length of an object id tells.
    let format = match from.len() {
        40 => "sha1",
        64 => "sha256",
        other => {
            return Err(format!(
                "{from} is no object id of a length git has: {other} characters"
            ));
        }
    };
    let initial = format!("--initial-branch={branch}");
    let object_format = format!("--object-format={format}");
    git_with(
        Git::Change,
        scratch,
        &inputs::isolated(&identity),
        &[
            "init",
            "--quiet",
            "--template=",
            &initial,
            &object_format,
            scratch::REPOSITORY,
        ],
    )
    .await?;
    let repository = scratch.join(scratch::REPOSITORY);
    let private = Private {
        git_dir: repository.join(".git"),
        dir: repository,
        with: lent.with(&identity),
    };
    equip(&private, &rules, &paths)?;
    // What it reads is what was lent and nothing else, before any command works on the checkout's files.
    let listed = bytes_with(
        &private.dir,
        &private.with,
        &["config", "--list", "--show-scope", "--null"],
    )
    .await?;
    lent.verified(&listed)?;
    // Its head is the commit the checkout's files are at, which is what the write is made from.
    git_with(
        Git::Change,
        &private.dir,
        &private.with,
        &["update-ref", "--no-deref", "HEAD", from],
    )
    .await?;
    Ok(Prepared {
        kind: Kind::Advance,
        work: String::new(),
        candidate: to.to_string(),
        branch: branch.to_string(),
        base: from.to_string(),
        checkout: dir.to_path_buf(),
        dirs: dirs.to_vec(),
        scratch: scratch.to_path_buf(),
        paths,
        private,
        lent,
        rules,
    })
}

/// A refusal with this added to its words.
fn also(why: NotMerged, more: &str) -> NotMerged {
    match why {
        NotMerged::Failed(mut failed) => {
            failed.why = format!("{}\n{more}", failed.why);
            NotMerged::Failed(failed)
        }
        moved => moved,
    }
}

/// Makes the merge commit of the work's head into the head of main in a repository of its own, under what the owner's
/// checkout lends it, and gives the objects it made to the project's repository. The repository stays, with the commit
/// held in it, for the update of the checkout to use; where the merge cannot be made it is taken away.
async fn prepare(
    project: &Project,
    place: &Place,
    main: &str,
    head: &str,
    message: &str,
    lent: Lent,
) -> Result<Prepared, String> {
    let repo = &project.repo;
    let paths = Paths {
        index: inputs::path_of(repo, &["rev-parse", "--path-format=absolute", "--git-path", "index"]).await?,
        common: inputs::path_of(repo, &["rev-parse", "--path-format=absolute", "--git-common-dir"]).await?,
    };
    let rules = inputs::discover(repo, &lent, &paths.common, true).await?;
    let scratch = checking(place);
    scratch::vacate(project, &scratch).await?;
    match make(project, &scratch, main, head, message, &lent, &rules, &paths).await {
        Ok((candidate, private)) => Ok(Prepared {
            kind: Kind::Merge,
            work: place.branch.clone(),
            candidate,
            branch: project.main.clone(),
            base: main.to_string(),
            checkout: repo.clone(),
            dirs: configuration_dirs(project, place),
            scratch,
            paths,
            private,
            lent,
            rules,
        }),
        Err(why) => match scratch::clear(project, &scratch).await {
            Ok(()) => Err(why),
            Err(cleanup) => Err(format!(
                "{why}\nThe repository used to prepare the merge could not be taken away: {cleanup}"
            )),
        },
    }
}

/// Makes the private repository, the merge in it, and the transfer of what the merge made.
#[allow(clippy::too_many_arguments)]
async fn make(
    project: &Project,
    scratch: &Path,
    main: &str,
    head: &str,
    message: &str,
    lent: &Lent,
    rules: &Rules,
    paths: &Paths,
) -> Result<(String, Private), String> {
    scratch::make(project, scratch)?;
    let identity = project.identity.get();
    // The object format is the project's, which the length of an object id tells.
    let format = match main.len() {
        40 => "sha1",
        64 => "sha256",
        other => {
            return Err(format!(
                "{main} is no object id of a length git has: {other} characters"
            ));
        }
    };
    let initial = format!("--initial-branch={}", project.main);
    let object_format = format!("--object-format={format}");
    git_with(
        Git::Change,
        scratch,
        &inputs::isolated(&identity),
        &[
            "init",
            "--quiet",
            "--template=",
            &initial,
            &object_format,
            scratch::REPOSITORY,
        ],
    )
    .await?;
    let dir = scratch.join(scratch::REPOSITORY);
    let private = Private {
        git_dir: dir.join(".git"),
        dir,
        with: lent.with(&identity),
    };
    equip(&private, rules, paths)?;
    // What it reads is what was lent and nothing else, before any file is written there.
    let listed = bytes_with(
        &private.dir,
        &private.with,
        &["config", "--list", "--show-scope", "--null"],
    )
    .await?;
    lent.verified(&listed)?;
    let attributes = match rules.local.is_empty() {
        true => None,
        false => Some(format!(
            "--attr-source={}",
            attributes_tree(&private, scratch, main, &rules.local).await?
        )),
    };
    let with_attributes = |args: &[&'static str], last: &[&str]| -> Vec<String> {
        attributes
            .iter()
            .cloned()
            .chain(args.iter().map(|arg| arg.to_string()))
            .chain(last.iter().map(|arg| arg.to_string()))
            .collect()
    };
    let checkout = with_attributes(&["checkout", "--quiet", "--detach"], &[main]);
    let checkout: Vec<&str> = checkout.iter().map(String::as_str).collect();
    git_with(Git::Change, &private.dir, &private.with, &checkout).await?;
    let merge = with_attributes(&["merge", "--no-ff", "-m"], &[message, head]);
    let merge: Vec<&str> = merge.iter().map(String::as_str).collect();
    git_with(Git::Change, &private.dir, &private.with, &merge).await?;
    let parents = git_with(
        Git::Read,
        &private.dir,
        &private.with,
        &["rev-list", "--parents", "-1", "HEAD"],
    )
    .await?;
    let mut fields = parents.split_whitespace();
    let candidate = match (fields.next(), fields.next(), fields.next(), fields.next()) {
        (Some(commit), Some(first), Some(second), None) if first == main && second == head => commit.to_string(),
        _ => return Err("git did not make a merge commit with main and the work as its parents".to_string()),
    };
    transfer(project, &private, &candidate, main, head).await?;
    // The commit is made and held; the head goes back to the commit the owner's files are at, which is what a write of
    // the merge into them is made from.
    git_with(
        Git::Change,
        &private.dir,
        &private.with,
        &["update-ref", "--no-deref", "HEAD", main, &candidate],
    )
    .await?;
    Ok((candidate, private))
}

/// Gives the private repository what it reads that is not configuration: the project's objects, through an alternate it
/// only reads; the repository's own attributes file; and the sparse selection of the checkout.
fn equip(private: &Private, rules: &Rules, paths: &Paths) -> Result<(), String> {
    use std::os::unix::ffi::OsStrExt;
    let objects = paths.common.join("objects");
    let named = objects.as_os_str().as_bytes();
    if named.contains(&b'\n') {
        return Err(format!(
            "{} holds a line break, which a list of alternate object directories cannot hold",
            objects.display()
        ));
    }
    let mut alternates = named.to_vec();
    alternates.push(b'\n');
    let write =
        |path: PathBuf, content: &[u8]| std::fs::write(&path, content).map_err(|e| format!("{}: {e}", path.display()));
    write(private.git_dir.join("objects/info/alternates"), &alternates)?;
    let info = private.git_dir.join("info");
    if rules.info.is_some() || matches!(rules.sparse, Some(Some(_))) {
        std::fs::create_dir_all(&info).map_err(|e| format!("{}: {e}", info.display()))?;
    }
    if let Some(content) = &rules.info {
        write(info.join("attributes"), content)?;
    }
    if let Some(Some(content)) = &rules.sparse {
        write(info.join("sparse-checkout"), content)?;
    }
    Ok(())
}

/// Makes the tree the merge reads its attributes from: the head of main's tree with the owner's untracked attribute
/// files in it. The files go in the private repository's objects only, through its own index, so that nothing of them
/// is in a tree of the merge, in the owner's checkout, or in the project's objects.
async fn attributes_tree(
    private: &Private,
    scratch: &Path,
    main: &str,
    local: &[(Vec<u8>, Vec<u8>)],
) -> Result<String, String> {
    let copies = scratch.join("attributes");
    std::fs::create_dir(&copies).map_err(|e| format!("{}: {e}", copies.display()))?;
    for (number, (_, content)) in local.iter().enumerate() {
        let copy = copies.join(number.to_string());
        std::fs::write(&copy, content).map_err(|e| format!("{}: {e}", copy.display()))?;
    }
    let utf8 = |path: &Path| {
        path.to_str().map(str::to_string).ok_or_else(|| {
            format!(
                "{} is not UTF-8, which git cannot be given here in its environment",
                path.display()
            )
        })
    };
    let mut with = private.with.clone();
    with.env.push(("GIT_DIR".to_string(), utf8(&private.git_dir)?));
    with.env
        .push(("GIT_INDEX_FILE".to_string(), utf8(&scratch.join("attributes.index"))?));
    git_with(Git::Change, &private.dir, &with, &["read-tree", main]).await?;
    // The copies are named by their numbers, from the directory they are in, so that no path holds a line break.
    let names: String = (0..local.len()).map(|number| format!("{number}\n")).collect();
    let hashed = crate::process::output_given(
        command(
            Git::Change,
            &copies,
            &with,
            &["hash-object", "-w", "--no-filters", "--stdin-paths"],
        ),
        names.as_bytes(),
        LIMIT,
    )
    .await?;
    if !hashed.status.success() {
        return Err(format!(
            "git hash-object failed for the local attributes: {}",
            String::from_utf8_lossy(&hashed.stderr).trim_end()
        ));
    }
    let printed = String::from_utf8_lossy(&hashed.stdout).into_owned();
    let ids: Vec<&str> = printed.lines().collect();
    if ids.len() != local.len() {
        return Err(format!(
            "git hash-object gave {} ids for {} local attribute files",
            ids.len(),
            local.len()
        ));
    }
    let mut listing = Vec::new();
    for ((directory, _), id) in local.iter().zip(ids) {
        listing.extend_from_slice(format!("100644 {id}\t").as_bytes());
        if !directory.is_empty() {
            listing.extend_from_slice(directory);
            listing.push(b'/');
        }
        listing.extend_from_slice(b".gitattributes\0");
    }
    let indexed = crate::process::output_given(
        command(
            Git::Change,
            &private.dir,
            &with,
            &["update-index", "-z", "--index-info"],
        ),
        &listing,
        LIMIT,
    )
    .await?;
    if !indexed.status.success() {
        return Err(format!(
            "git update-index failed for the local attributes: {}",
            String::from_utf8_lossy(&indexed.stderr).trim_end()
        ));
    }
    git_with(Git::Change, &private.dir, &with, &["write-tree"]).await
}

/// Gives the project's repository the objects the merge made, and no other: what the commit reaches that neither
/// parent reaches. The files of the owner's that the merge was made by are in no such object. They go as a pack: it is
/// written to a file in the private repository, and the project's repository reads it from there, so that the engine
/// holds no more of it than a buffer, however many objects the merge made.
async fn transfer(project: &Project, private: &Private, candidate: &str, main: &str, head: &str) -> Result<(), String> {
    let wanted = format!("{candidate}\n^{main}\n^{head}\n");
    let base = private.git_dir.join(PACK);
    let base = base
        .to_str()
        .ok_or_else(|| format!("{} is not UTF-8, which git cannot be given here", base.display()))?;
    let packed = crate::process::output_given(
        command(
            Git::Read,
            &private.dir,
            &private.with,
            &["pack-objects", "--revs", "-q", base],
        ),
        wanted.as_bytes(),
        LIMIT,
    )
    .await?;
    if !packed.status.success() {
        return Err(format!(
            "git pack-objects failed for the merge: {}",
            String::from_utf8_lossy(&packed.stderr).trim_end()
        ));
    }
    // It prints the name of the pack it wrote, the checksum its file is named by.
    let name = String::from_utf8_lossy(&packed.stdout).trim().to_string();
    if name.is_empty() || !name.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(format!(
            "git pack-objects gave {name:?} for the merge, which is not the name of a pack"
        ));
    }
    let pack = private.git_dir.join(format!("{PACK}-{name}.pack"));
    let unpacked = crate::process::output_given_file(
        command(Git::Change, &project.repo, &With::default(), &["unpack-objects", "-q"]),
        &pack,
        LIMIT,
    )
    .await?;
    if !unpacked.status.success() {
        return Err(format!(
            "git unpack-objects failed in {}: {}",
            project.repo.display(),
            String::from_utf8_lossy(&unpacked.stderr).trim_end()
        ));
    }
    Ok(())
}
