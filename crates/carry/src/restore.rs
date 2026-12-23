//! Takes back what a round of a line that changes only the project's tests committed outside them, in two steps, between
//! which the restore is kept with the work. [`keep_edit`] commits an edit of such a file that was not committed, which
//! only preserves it, so that the version the agent made stands in one commit of the branch. [`put_back`] then gives
//! each file the content it is to hold, in a commit of the engine's own. [`judged`] says what came of a restore by what
//! the head holds. Only the named paths are touched: what the worktree holds of other files stays as it is, which is
//! why the commits are made in the worktree and not by the update that takes a whole commit into it, which refuses any
//! uncommitted change.

use std::path::{Path, PathBuf};

use work::RestoreFile;

use crate::git::{self, Place, With};
use crate::programs::Git;
use crate::settings::Project;

/// What the head holds of the files of a restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Judged {
    /// Each file holds what it is to be put back to.
    Made,
    /// Each file holds that or what the round left, and one of them the latter.
    Owed,
    /// Some file holds neither: a person changed it.
    Settled,
}

/// The worktree of the work, refused where no file of it can be committed: a merge is under way, or it is off the work's
/// branch.
async fn fit(project: &Project, place: &Place) -> Result<PathBuf, String> {
    git::configuration(project, place).await?;
    let dir = git::worktree(place)?;
    if let Some(off) = git::on_branch(place).await? {
        return Err(format!("the worktree is not on the work's branch: {:?}", off.slots()));
    }
    if git::merging(&dir).await? {
        return Err("a merge is under way in the worktree".to_string());
    }
    Ok(dir)
}

fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

/// Commits an edit of one of the paths that the branch does not hold, with `message`, by the installation's identity,
/// and gives the branch's head, which then holds the agent's version of each. Each path comes with the commit whose
/// content it is to be put back to: an edit that is that content already is a restore stopped part way, and no edit of
/// the agent's.
pub(crate) async fn keep_edit(
    project: &Project,
    place: &Place,
    files: &[(String, Option<String>)],
    message: &str,
) -> Result<String, String> {
    let dir = fit(project, place).await?;
    let mut edited = Vec::new();
    for (path, from) in files {
        let spec = literal(path);
        if !changed_in_worktree(&dir, &spec).await? {
            continue;
        }
        if let Some(from) = from
            && holds(&dir, from, path).await?
        {
            continue;
        }
        edited.push(spec);
    }
    if !edited.is_empty() {
        let specs: Vec<&str> = edited.iter().map(String::as_str).collect();
        let mut add = vec!["add", "-A", "--"];
        add.extend(&specs);
        git::git(Git::Change, &dir, &add).await?;
        commit_only(&dir, &With::by(&project.identity.get()), message, &specs).await?;
    }
    git::git(Git::Read, &dir, &["rev-parse", "HEAD"]).await
}

/// The content of the path in the commit, as git names it; none where it holds no file there.
pub(crate) async fn content(dir: &Path, of: &str, path: &str) -> Result<Option<String>, String> {
    let name = format!("{of}:{path}");
    let said = git::said(Git::Read, dir, &["rev-parse", "--quiet", "--verify", &name]).await?;
    match said.code {
        Some(0) => Ok(Some(said.out)),
        Some(1) => Ok(None),
        _ => Err(format!("git rev-parse {name} failed: {}", said.err)),
    }
}

/// What came of the restore of each of these files, in their order, by what the head holds. A file with no content to
/// be put back to is owed while it holds what the round left.
pub(crate) async fn judged(place: &Place, files: &[RestoreFile]) -> Result<Vec<Judged>, String> {
    let dir = git::worktree(place)?;
    let mut judged = Vec::with_capacity(files.len());
    for file in files {
        if let Some(from) = &file.from
            && same(&dir, from, &file.path).await?
        {
            judged.push(Judged::Made);
            continue;
        }
        let held = content(&dir, "HEAD", &file.path).await?;
        judged.push(match held == file.refused {
            true => Judged::Owed,
            false => Judged::Settled,
        });
    }
    Ok(judged)
}

/// Whether the head holds the path as the commit does: its content and its mode, and no file where it holds none.
async fn same(dir: &Path, of: &str, path: &str) -> Result<bool, String> {
    let spec = literal(path);
    let args = [
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--quiet",
        of,
        "HEAD",
        "--",
        &spec,
    ];
    let said = git::said(Git::Read, dir, &args).await?;
    match said.code {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(format!("git diff of {path} from {of} failed: {}", said.err)),
    }
}

/// Puts each file back to the content it is to hold, and commits that with `message`, by the installation's identity.
/// Run again after it stopped part way, it finishes what is left, and does nothing where nothing is. Why where it cannot
/// be done, with no file put back: a merge is under way, the worktree is off the work's branch, or no content is known
/// for a file.
pub(crate) async fn put_back(
    project: &Project,
    place: &Place,
    files: &[RestoreFile],
    message: &str,
) -> Result<(), String> {
    let dir = fit(project, place).await?;
    let mut named = Vec::with_capacity(files.len());
    for file in files {
        let Some(from) = file.from.as_deref() else {
            return Err(format!("no one content is known to put `{}` back to", file.path));
        };
        named.push((literal(&file.path), file.path.as_str(), from));
    }
    for (spec, path, from) in &named {
        match content(&dir, from, path).await? {
            Some(_) => git::git(Git::Change, &dir, &["checkout", "-q", from, "--", spec]).await?,
            None => git::git(Git::Change, &dir, &["rm", "-q", "-f", "--ignore-unmatch", "--", spec]).await?,
        };
    }
    let mut specs = Vec::new();
    for (spec, path, _) in &named {
        // A path neither the head nor the index holds is put back already, and `commit` takes no such path.
        if content(&dir, "HEAD", path).await?.is_some()
            || !git::git(Git::Read, &dir, &["ls-files", "--", spec]).await?.is_empty()
        {
            specs.push(spec.as_str());
        }
    }
    if !specs.is_empty() {
        commit_only(&dir, &With::by(&project.identity.get()), message, &specs).await?;
    }
    Ok(())
}

/// Commits what the worktree has of these paths and nothing else; nothing where they are as the head has them.
async fn commit_only(dir: &Path, with: &With, message: &str, specs: &[&str]) -> Result<(), String> {
    let mut diff = vec!["diff", "--no-ext-diff", "--no-textconv", "--quiet", "HEAD", "--"];
    diff.extend(specs);
    if git::said(Git::Read, dir, &diff).await?.code == Some(0) {
        return Ok(());
    }
    let mut commit = vec!["commit", "-q", "-m", message, "--only", "--"];
    commit.extend(specs);
    git::git_with(Git::Change, dir, with, &commit).await?;
    Ok(())
}

/// Whether the worktree or the index holds the path otherwise than the head, or holds it untracked.
async fn changed_in_worktree(dir: &Path, spec: &str) -> Result<bool, String> {
    let args = [
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--no-renames",
        "--",
        spec,
    ];
    Ok(!git::git(Git::Read, dir, &args).await?.is_empty())
}

/// Whether the worktree holds the path as the commit does, absent where it is absent there.
async fn holds(dir: &Path, of: &str, path: &str) -> Result<bool, String> {
    let here = dir.join(path).symlink_metadata().is_ok();
    let Some(wanted) = content(dir, of, path).await? else {
        return Ok(!here);
    };
    if !here {
        return Ok(false);
    }
    Ok(wanted == git::git(Git::Read, dir, &["hash-object", "--", path]).await?)
}

#[cfg(test)]
mod tests {
    //! Against a work's branch in a repository made for each test, git's own reads of it the oracle.

    use store::WorkNumber;

    use super::*;
    use crate::git::tests::{Repo, commit, run};

    /// A started work whose branch holds these files.
    async fn started(files: &[(&str, &str)]) -> (Repo, Place, String) {
        let repo = Repo::new("true");
        let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ())
            .await
            .unwrap();
        let place = started.place;
        for (file, text) in files {
            write(&place, file, text);
        }
        let began = run(&place.dir, &["rev-parse", "HEAD"]);
        (repo, place, began)
    }

    fn write(place: &Place, file: &str, text: &str) {
        if let Some(parent) = place.dir.join(file).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        commit(&place.dir, file, text);
    }

    /// The files of a restore to what `from` holds, the branch's head holding what the round left.
    async fn files(place: &Place, paths: &[&str], from: &str) -> Vec<RestoreFile> {
        let mut files = Vec::new();
        for path in paths {
            files.push(RestoreFile {
                path: path.to_string(),
                from: Some(from.to_string()),
                refused: content(&place.dir, "HEAD", path).await.unwrap(),
            });
        }
        files
    }

    /// Both steps, as the engine takes them: the commit of the agent's version, which it gives, and the files.
    async fn restore(repo: &Repo, place: &Place, paths: &[&str], from: &str) -> String {
        let named: Vec<_> = (paths.iter())
            .map(|path| (path.to_string(), Some(from.to_string())))
            .collect();
        let agents = keep_edit(&repo.project, place, &named, "Keep").await.unwrap();
        let files = files(place, paths, from).await;
        put_back(&repo.project, place, &files, "Restore").await.unwrap();
        agents
    }

    fn differing(place: &Place, from: &str) -> String {
        run(&place.dir, &["diff", "--name-only", "--no-renames", from, "HEAD"])
    }

    // Fails where an added, changed or deleted file is left as the round made it, a name with `*` takes in another
    // file, or a test file the round committed is taken back with the rest.
    #[tokio::test]
    async fn each_named_file_is_put_back_and_the_others_stay() {
        let (repo, place, began) = started(&[("src/a.rs", "a\n"), ("src/b.rs", "b\n"), ("src/d.rs", "d\n")]).await;
        write(&place, "src/a.rs", "changed\n");
        run(&place.dir, &["rm", "-q", "src/b.rs"]);
        run(&place.dir, &["commit", "-q", "-m", "Remove"]);
        run(&place.dir, &["mv", "src/d.rs", "src/e.rs"]);
        run(&place.dir, &["commit", "-q", "-m", "Rename"]);
        write(&place, "src/*.rs", "added\n");
        write(&place, "tests/t.rs", "a test\n");
        let named = ["src/*.rs", "src/a.rs", "src/b.rs", "src/d.rs", "src/e.rs"];
        restore(&repo, &place, &named, &began).await;
        assert_eq!(differing(&place, &began), "tests/t.rs");
        assert_eq!(run(&place.dir, &["status", "--porcelain"]), "");
    }

    // Fails where an uncommitted edit of another file is committed or lost, or the edit of a named file is lost with
    // no commit that holds it.
    #[tokio::test]
    async fn an_uncommitted_edit_is_kept_in_the_commit_of_the_agents_version_or_left_where_it_is() {
        let (repo, place, began) = started(&[("src/a.rs", "a\n"), ("tests/t.rs", "t\n")]).await;
        write(&place, "src/a.rs", "committed\n");
        std::fs::write(place.dir.join("src/a.rs"), "edited\n").unwrap();
        std::fs::write(place.dir.join("tests/t.rs"), "half a test\n").unwrap();
        let agents = restore(&repo, &place, &["src/a.rs"], &began).await;
        assert_eq!(run(&place.dir, &["show", &format!("{agents}:src/a.rs")]), "edited");
        assert_eq!(differing(&place, &began), "");
        assert_eq!(
            std::fs::read_to_string(place.dir.join("tests/t.rs")).unwrap(),
            "half a test\n"
        );
        assert_eq!(run(&place.dir, &["diff", "--name-only", "HEAD"]), "tests/t.rs");
    }

    // Fails where a restore run again makes another commit or fails, or what came of it is read from the head wrongly:
    // the engine's own commit is not a person's change.
    #[tokio::test]
    async fn a_restore_made_already_is_not_made_again_and_reads_as_made() {
        let (repo, place, began) = started(&[("src/a.rs", "a\n")]).await;
        write(&place, "src/a.rs", "changed\n");
        write(&place, "src/new.rs", "new\n");
        let named = files(&place, &["src/a.rs", "src/new.rs"], &began).await;
        assert_eq!(judged(&place, &named).await, Ok(vec![Judged::Owed, Judged::Owed]));
        put_back(&repo.project, &place, &named, "Restore").await.unwrap();
        assert_eq!(judged(&place, &named).await, Ok(vec![Judged::Made, Judged::Made]));
        let after = run(&place.dir, &["rev-parse", "HEAD"]);
        put_back(&repo.project, &place, &named, "Restore").await.unwrap();
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), after);
        write(&place, "src/a.rs", "a person's\n");
        assert_eq!(judged(&place, &named).await, Ok(vec![Judged::Settled, Judged::Made]));
    }

    // Fails where a file is put back while a merge is under way, or where no content is named for one.
    #[tokio::test]
    async fn a_restore_that_cannot_be_made_changes_nothing() {
        let (repo, place, began) = started(&[("src/a.rs", "a\n")]).await;
        write(&place, "src/a.rs", "changed\n");
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let mut named = files(&place, &["src/a.rs"], &began).await;
        named[0].from = None;
        assert!(put_back(&repo.project, &place, &named, "Restore").await.is_err());
        commit(&repo.project.repo, "story.txt", "main's\n");
        run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
        let named = files(&place, &["src/a.rs"], &began).await;
        assert!(put_back(&repo.project, &place, &named, "Restore").await.is_err());
        assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(
            std::fs::read_to_string(place.dir.join("src/a.rs")).unwrap(),
            "changed\n"
        );
    }
}
