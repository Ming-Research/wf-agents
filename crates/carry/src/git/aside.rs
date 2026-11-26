//! What stands in the way of the engine's merge of main into a work's worktree: a file git does not track, at a path
//! the merge writes, which git would refuse to overwrite. The engine moves it out of the worktree, as it is, into a
//! directory beside the worktree (`<worktree>.aside`) and merges; where the merge then fails, it moves it back. What
//! was moved is read from that directory, never kept in memory: the files stand under `<worktree>.aside/<name>/`,
//! keeping the path they had in the worktree, where `<name>` is the commit of main merged, or that and `-2`, `-3`, and
//! so on where the first stands already, so that the engine may stop at any step and what it moved is still said.

use std::path::{Path, PathBuf};

use super::{said, text};

/// The directory beside the worktree that holds what the engine set aside from it.
pub(crate) fn aside_of(dir: &Path) -> PathBuf {
    let mut aside = dir.as_os_str().to_owned();
    aside.push(".aside");
    PathBuf::from(aside)
}

/// The name of the directory under [`aside_of`] for main's head: the head as a directory's name, every character that
/// is not a letter, a digit, `.`, `_` or `-` made `_`.
fn named(main: &str) -> String {
    main.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Whether the directory called `found` under [`aside_of`] is one of main's head: its name, or its name and `-` and a
/// number.
fn is_of(found: &str, name: &str) -> bool {
    match found.strip_prefix(name) {
        Some("") => true,
        Some(rest) => rest
            .strip_prefix('-')
            .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())),
        None => false,
    }
}

/// The directories under [`aside_of`] that are of main's head, in the order of their names.
fn directories(dir: &Path, main: &str) -> Vec<PathBuf> {
    let name = named(main);
    let Ok(entries) = std::fs::read_dir(aside_of(dir)) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| is_of(&entry.file_name().to_string_lossy(), &name))
        .map(|entry| entry.path())
        .collect();
    found.sort();
    found
}

/// Every file under the directory, as the path from it with `/` between its parts, in the order of the paths; a
/// symbolic link is a file, and is not followed.
fn files_under(root: &Path) -> Vec<String> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                walk(root, &path, out);
            } else if let Ok(rest) = path.strip_prefix(root) {
                let parts: Vec<String> = rest.iter().map(|part| part.to_string_lossy().into_owned()).collect();
                out.push(parts.join("/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out.sort();
    out
}

/// Where the files the engine set aside for main's head now stand, one to a file, each the whole path of the file,
/// which ends with the path it had in the worktree; none where it set none aside.
pub(crate) fn set_aside_for(dir: &Path, main: &str) -> Vec<String> {
    let mut out = Vec::new();
    for root in directories(dir, main) {
        for file in files_under(&root) {
            out.push(text(&root.join(file)));
        }
    }
    out
}

/// The paths of the worktree that stand in the way of merging main's head at `main` into it: each file git does not
/// track and does not ignore that is at a path the merge adds, that holds a path the merge adds, or that is under one
/// the merge adds as a file. Worked out without changing anything, with main's attributes, and without parsing a word
/// git says; paths are compared as git compares them, ignoring the case of letters where `core.ignorecase` is true.
/// Where the worktree holds no such file the merge is not worked out.
async fn in_the_way(dir: &Path, main: &str) -> Result<Vec<String>, String> {
    // The cheap question first: most worktrees hold no such file, and then nothing else is worked out.
    let untracked = said(dir, &["ls-files", "--others", "--exclude-standard", "-z"]).await?;
    if !untracked.ok {
        return Err(format!("git ls-files in {} failed: {}", dir.display(), untracked.err));
    }
    if untracked.out.is_empty() {
        return Ok(Vec::new());
    }
    let attributes = super::attributes_of(main);
    let merged = said(dir, &[attributes.as_str(), "merge-tree", "--write-tree", main, "HEAD"]).await?;
    // A merge with a conflict has no tree to read; git says why it refuses, and the caller says it as it is.
    if merged.code != Some(0) {
        return Ok(Vec::new());
    }
    let Some(tree) = merged.out.lines().next() else {
        return Ok(Vec::new());
    };
    let added = said(
        dir,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=A",
            "-z",
            "HEAD",
            tree,
        ],
    )
    .await?;
    if !added.ok {
        return Err(format!("git diff in {} failed: {}", dir.display(), added.err));
    }
    let added: Vec<&str> = added.out.split('\0').filter(|path| !path.is_empty()).collect();
    if added.is_empty() {
        return Ok(Vec::new());
    }
    let folded = said(dir, &["config", "--type=bool", "--get", "core.ignorecase"]).await?;
    let fold = folded.ok && folded.out == "true";
    let key = |path: &str| if fold { path.to_lowercase() } else { path.to_string() };
    let added: Vec<String> = added.iter().map(|path| key(path)).collect();
    let blocks = |path: &str| {
        let path = key(path);
        added
            .iter()
            .any(|add| path == *add || path.starts_with(&format!("{add}/")) || add.starts_with(&format!("{path}/")))
    };
    Ok(untracked
        .out
        .split('\0')
        .filter(|path| !path.is_empty() && blocks(path))
        .map(str::to_string)
        .collect())
}

/// Moves what stands in the way of merging main's head at `main` into the worktree out of it, as it is, to where
/// [`set_aside_for`] reads it. Nothing is moved where nothing is in the way, and nothing is overwritten.
pub(crate) async fn set_aside(dir: &Path, main: &str) -> Result<(), String> {
    let moving = in_the_way(dir, main).await?;
    if moving.is_empty() {
        return Ok(());
    }
    let aside = aside_of(dir);
    let name = named(main);
    let mut kept = aside.join(&name);
    let mut n = 1;
    while kept.exists() {
        n += 1;
        kept = aside.join(format!("{name}-{n}"));
    }
    for path in moving {
        let (from, to) = (dir.join(&path), kept.join(&path));
        if let Some(parent) = to.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        // Beside the worktree, so on the same file system; where it is not, the file is copied and then taken away.
        if tokio::fs::rename(&from, &to).await.is_err() {
            tokio::fs::copy(&from, &to)
                .await
                .map_err(|e| format!("{} could not be moved to {}: {e}", from.display(), to.display()))?;
            tokio::fs::remove_file(&from)
                .await
                .map_err(|e| format!("{}: {e}", from.display()))?;
        }
        // The directories the file stood in, left empty, would stand where the merge may write a file.
        let mut parent = from.parent();
        while let Some(up) = parent.filter(|up| *up != dir && up.starts_with(dir)) {
            if tokio::fs::remove_dir(up).await.is_err() {
                break;
            }
            parent = up.parent();
        }
    }
    Ok(())
}

/// Moves the files set aside for main's head back to their paths in the worktree, each where nothing stands at its
/// path, and takes away the directories that are empty after; gives where the files that could not go back still
/// stand. A file that goes back is where it was, so the worktree is as it was.
pub(crate) async fn put_back(dir: &Path, main: &str) -> Vec<String> {
    for root in directories(dir, main) {
        for file in files_under(&root) {
            let (from, to) = (root.join(&file), dir.join(&file));
            if to.symlink_metadata().is_ok() {
                continue;
            }
            if let Some(parent) = to.parent()
                && tokio::fs::create_dir_all(parent).await.is_err()
            {
                continue;
            }
            if tokio::fs::rename(&from, &to).await.is_err() && tokio::fs::copy(&from, &to).await.is_ok() {
                let _ = tokio::fs::remove_file(&from).await;
            }
        }
        prune(&root);
    }
    let _ = std::fs::remove_dir(aside_of(dir));
    set_aside_for(dir, main)
}

/// Takes away the directory and every directory under it that holds nothing.
fn prune(at: &Path) {
    if let Ok(entries) = std::fs::read_dir(at) {
        for entry in entries.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                prune(&entry.path());
            }
        }
    }
    let _ = std::fs::remove_dir(at);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::tests::{Repo, WHOSE, commit, run};
    use crate::git::{remove, start, take_in, uncommitted};
    use store::WorkNumber;

    const WORK: WorkNumber = WorkNumber(1);

    /// A repository and a started work whose branch holds one commit of its own.
    async fn begun() -> (Repo, PathBuf) {
        let repo = Repo::new("true");
        let started = start(&repo.project, &repo.place(WORK), "main", "main").await.unwrap();
        commit(&started.place.dir, "farewell.txt", "Bye.\n");
        (repo, started.place.dir)
    }

    /// Writes a file git does not track in the worktree, with the directories above it.
    fn leave(dir: &Path, file: &str, text: &str) {
        let at = dir.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }

    /// Commits a file, with the directories above it, on the repository's main branch.
    fn on_main(repo: &Repo, file: &str, text: &str) -> String {
        let at = repo.project.repo.join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        commit(&repo.project.repo, file, text)
    }

    fn stands(dir: &Path, main: &str, file: &str) -> String {
        text(&aside_of(dir).join(main).join(file))
    }

    // What a merge of main must not be stopped by: a file git does not track, at a path main adds. It is kept as it was
    // outside the worktree, the merge is made, and the worktree holds main's file.
    #[tokio::test]
    async fn a_file_at_a_path_main_adds_is_set_aside_and_the_merge_is_made() {
        let (repo, dir) = begun().await;
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        leave(&dir, "weather.txt", "Mine.\n");
        leave(&dir, "scratch.txt", "Not in the way.\n");
        let (made, ours) = take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        assert!(ours);
        assert_eq!(run(&dir, &["rev-parse", "HEAD"]), made);
        assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
        let kept = stands(&dir, &main, "weather.txt");
        assert_eq!(set_aside_for(&dir, &main), std::slice::from_ref(&kept));
        assert_eq!(std::fs::read_to_string(kept).unwrap(), "Mine.\n");
        let left = std::fs::read_to_string(dir.join("scratch.txt"));
        assert_eq!(
            left.as_deref().ok(),
            Some("Not in the way.\n"),
            "what is not in the way stays"
        );
        assert_eq!(run(&dir, &["status", "--porcelain"]), "?? scratch.txt");
    }

    // Where nothing stands in the way nothing is moved, and no directory is made.
    #[tokio::test]
    async fn nothing_is_moved_where_nothing_stands_in_the_way() {
        let (repo, dir) = begun().await;
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        leave(&dir, "scratch.txt", "Not in the way.\n");
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        assert!(set_aside_for(&dir, &main).is_empty());
        assert!(!aside_of(&dir).exists());
    }

    // A file git ignores is overwritten by git itself: it is no residue to keep.
    #[tokio::test]
    async fn an_ignored_file_is_not_set_aside() {
        let repo = Repo::new("true");
        commit(&repo.project.repo, ".gitignore", "weather.txt\n");
        let started = start(&repo.project, &repo.place(WORK), "main", "main").await.unwrap();
        let dir = started.place.dir;
        commit(&dir, "farewell.txt", "Bye.\n");
        std::fs::write(repo.project.repo.join("weather.txt"), "Sunny.\n").unwrap();
        run(&repo.project.repo, &["add", "-f", "weather.txt"]);
        run(&repo.project.repo, &["commit", "-q", "-m", "Write weather.txt"]);
        let main = run(&repo.project.repo, &["rev-parse", "HEAD"]);
        leave(&dir, "weather.txt", "Mine.\n");
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        assert!(set_aside_for(&dir, &main).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
    }

    // The three ways a path is in the way besides standing where main adds a file: a file where main adds a directory,
    // a directory of files where main adds a file, and the new name of a file main renamed.
    #[tokio::test]
    async fn a_file_under_or_over_a_path_main_adds_and_the_new_name_of_a_renamed_file_are_in_the_way() {
        let (repo, dir) = begun().await;
        on_main(&repo, "docs/guide.txt", "Guide.\n");
        on_main(&repo, "notes", "A file.\n");
        run(&repo.project.repo, &["mv", "greeting.txt", "hello.txt"]);
        run(&repo.project.repo, &["commit", "-q", "-m", "Rename greeting.txt"]);
        let main = run(&repo.project.repo, &["rev-parse", "HEAD"]);
        leave(&dir, "docs", "A file where a directory goes.\n");
        leave(&dir, "notes/a.txt", "A directory where a file goes.\n");
        leave(&dir, "hello.txt", "The new name.\n");
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        let moved: Vec<String> = ["docs", "hello.txt", "notes/a.txt"]
            .iter()
            .map(|file| stands(&dir, &main, file))
            .collect();
        assert_eq!(set_aside_for(&dir, &main), moved);
        assert_eq!(std::fs::read_to_string(dir.join("docs/guide.txt")).unwrap(), "Guide.\n");
        assert_eq!(std::fs::read_to_string(dir.join("notes")).unwrap(), "A file.\n");
        assert_eq!(std::fs::read_to_string(dir.join("hello.txt")).unwrap(), "Hello.\n");
        assert_eq!(run(&dir, &["status", "--porcelain"]), "");
    }

    // Paths are compared as git compares them: where the repository ignores the case of letters in them, a file that
    // differs from an added path by case only is the one in the way.
    #[tokio::test]
    async fn paths_are_compared_by_the_repositorys_rule_of_case() {
        let (repo, dir) = begun().await;
        run(&dir, &["config", "core.ignorecase", "true"]);
        let main = on_main(&repo, "README.md", "Read me.\n");
        leave(&dir, "Readme.MD", "Mine.\n");
        let cut = in_the_way(&dir, &main).await.unwrap();
        assert_eq!(cut, ["Readme.MD"]);
    }

    // A directory under the engine's name for main taken already is not written over: the next is numbered.
    #[tokio::test]
    async fn a_directory_taken_already_is_not_written_over() {
        let (repo, dir) = begun().await;
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        let before = aside_of(&dir).join(&main);
        std::fs::create_dir_all(&before).unwrap();
        std::fs::write(before.join("older.txt"), "Older.\n").unwrap();
        leave(&dir, "weather.txt", "Mine.\n");
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        let second = text(&aside_of(&dir).join(format!("{main}-2")).join("weather.txt"));
        assert_eq!(std::fs::read_to_string(&second).unwrap(), "Mine.\n");
        assert_eq!(
            std::fs::read_to_string(before.join("older.txt")).unwrap(),
            "Older.\n",
            "what was there is as it was"
        );
        assert_eq!(
            set_aside_for(&dir, &main),
            [text(&before.join("older.txt")), second],
            "both are said, in the order of their directories"
        );
    }

    // Where the merge still fails, for a change to a file main changed that is not committed, what was set aside goes
    // back where it was and no directory is left to be read as a move; the worktree is as it was.
    #[tokio::test]
    async fn what_was_set_aside_goes_back_where_the_merge_then_fails() {
        let (repo, dir) = begun().await;
        on_main(&repo, "greeting.txt", "Good day.\n");
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        std::fs::write(dir.join("greeting.txt"), "Hello, you.\n").unwrap();
        leave(&dir, "weather.txt", "Mine.\n");
        let (head, status) = (run(&dir, &["rev-parse", "HEAD"]), run(&dir, &["status", "--porcelain"]));
        let failed = take_in(&dir, &main, &repo.project, WHOSE)
            .await
            .expect_err("git refuses the change");
        assert!(failed.contains("would be overwritten by merge"), "{failed}");
        assert!(failed.contains("put 1 back where they were"), "{failed}");
        assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Mine.\n");
        assert!(set_aside_for(&dir, &main).is_empty());
        assert!(!aside_of(&dir).exists(), "no empty directory is left");
        assert_eq!(run(&dir, &["rev-parse", "HEAD"]), head);
        assert_eq!(run(&dir, &["status", "--porcelain"]), status);
        assert_eq!(uncommitted(&dir).await.unwrap(), " M greeting.txt");
    }

    // Where the merge fails and another file stands at the path of one set aside, what stands there is not written
    // over: each of the two is kept, one at the path and one beside the worktree, and the error says where the one
    // beside is.
    #[tokio::test]
    async fn a_file_that_cannot_go_back_is_left_beside_the_worktree_and_said_and_nothing_is_written_over() {
        let (repo, dir) = begun().await;
        on_main(&repo, "greeting.txt", "Good day.\n");
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        std::fs::write(dir.join("greeting.txt"), "Hello, you.\n").unwrap();
        leave(&dir, "weather.txt", "First.\n");
        // The engine stopped after the move; a file has come to stand at the path since.
        set_aside(&dir, &main).await.unwrap();
        leave(&dir, "weather.txt", "Second.\n");
        let failed = take_in(&dir, &main, &repo.project, WHOSE)
            .await
            .expect_err("git refuses the change");
        assert!(failed.contains("would be overwritten by merge"), "{failed}");
        assert!(
            failed.contains("set 2 file(s) aside") && failed.contains("put 1 back"),
            "{failed}"
        );
        let left = set_aside_for(&dir, &main);
        let [beside] = left.as_slice() else {
            panic!("{left:?}");
        };
        assert!(
            failed.contains(beside.as_str()),
            "the error says where it stands: {failed}"
        );
        let mut both = [
            std::fs::read_to_string(dir.join("weather.txt")).unwrap(),
            std::fs::read_to_string(beside).unwrap(),
        ];
        both.sort();
        assert_eq!(both, ["First.\n", "Second.\n"], "neither is lost nor written over");
    }

    // A directory that is a repository of its own, set aside where main adds a file, goes back as it was where the merge
    // then fails: with the directories of the repository that hold no file too, without which git no longer finds it.
    #[tokio::test]
    async fn a_repository_of_its_own_goes_back_whole_where_the_merge_then_fails() {
        let (repo, dir) = begun().await;
        on_main(&repo, "greeting.txt", "Good day.\n");
        let main = on_main(&repo, "tools", "A file.\n");
        std::fs::write(dir.join("greeting.txt"), "Hello, you.\n").unwrap();
        std::fs::create_dir(dir.join("tools")).unwrap();
        run(&dir.join("tools"), &["init", "-q"]);
        std::fs::write(dir.join("tools/note.txt"), "Mine.\n").unwrap();
        take_in(&dir, &main, &repo.project, WHOSE)
            .await
            .expect_err("git refuses the change");
        assert_eq!(run(&dir.join("tools"), &["rev-parse", "--git-dir"]), ".git");
        assert!(dir.join("tools/.git/refs/heads").is_dir() && dir.join("tools/.git/objects/pack").is_dir());
        assert_eq!(std::fs::read_to_string(dir.join("tools/note.txt")).unwrap(), "Mine.\n");
        assert!(!aside_of(&dir).exists(), "nothing is left beside the worktree");
    }

    // The names git gives with `-z` are taken whole, whatever they hold: a space at the start, two in a row, letters
    // outside ASCII, and a space at the end of the name that is the last of them.
    #[tokio::test]
    async fn files_with_spaces_and_letters_outside_ascii_in_their_names_are_set_aside_whole() {
        let (repo, dir) = begun().await;
        let names = [" lead.txt", "two  words.txt", "天气.txt", "天气.txt "];
        let mut main = String::new();
        for name in names {
            main = on_main(&repo, name, "Sunny.\n");
        }
        for name in names {
            leave(&dir, name, &format!("Mine {name}.\n"));
        }
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        let mut moved: Vec<String> = names.iter().map(|name| stands(&dir, &main, name)).collect();
        moved.sort();
        assert_eq!(set_aside_for(&dir, &main), moved);
        for name in names {
            let kept = std::fs::read_to_string(stands(&dir, &main, name)).unwrap();
            assert_eq!(kept, format!("Mine {name}.\n"), "kept as it was");
            let said = std::fs::read_to_string(dir.join(name)).unwrap();
            assert_eq!(said, "Sunny.\n", "the worktree holds main's file");
        }
        assert_eq!(run(&dir, &["ls-files", "--others", "--exclude-standard"]), "");
    }

    // The record is the directory: a merge given again after the engine stopped, between the move and the merge or
    // after the merge, still says what was moved, and moves nothing again.
    #[tokio::test]
    async fn what_was_set_aside_is_still_said_after_the_engine_stopped_at_any_step() {
        let (repo, dir) = begun().await;
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        leave(&dir, "weather.txt", "Mine.\n");
        // Stopped after the move, before the merge.
        set_aside(&dir, &main).await.unwrap();
        assert!(!dir.join("weather.txt").exists());
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        let kept = stands(&dir, &main, "weather.txt");
        assert_eq!(
            set_aside_for(&dir, &main),
            std::slice::from_ref(&kept),
            "after the merge made over what was moved"
        );
        // Stopped after the merge, before its result was kept.
        let again = take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        assert!(again.1, "the merge is the engine's");
        assert_eq!(set_aside_for(&dir, &main), [kept]);
        assert!(!aside_of(&dir).join(format!("{main}-2")).exists());
    }

    // What the engine set aside goes with the worktree when the work ends.
    #[tokio::test]
    async fn taking_the_worktree_away_takes_what_was_set_aside_away() {
        let (repo, dir) = begun().await;
        let main = on_main(&repo, "weather.txt", "Sunny.\n");
        leave(&dir, "weather.txt", "Mine.\n");
        take_in(&dir, &main, &repo.project, WHOSE).await.unwrap();
        assert!(aside_of(&dir).exists());
        remove(&repo.project, &repo.place(WORK)).await.unwrap();
        assert!(!aside_of(&dir).exists());
        assert!(!dir.exists());
    }

    #[test]
    fn a_head_is_named_as_a_directory_and_its_numbered_directories_are_its_own() {
        assert_eq!(named("refs/heads/main"), "refs_heads_main");
        assert_eq!(named("0a1b2c"), "0a1b2c");
        assert!(is_of("0a1b2c", "0a1b2c") && is_of("0a1b2c-2", "0a1b2c") && is_of("0a1b2c-13", "0a1b2c"));
        assert!(!is_of("0a1b2c-", "0a1b2c") && !is_of("0a1b2c-x", "0a1b2c") && !is_of("0a1b2c2", "0a1b2c"));
        assert!(!is_of("0a1b2", "0a1b2c"));
    }
}
