//! The move of a checked-out main forward ([`follow_main`]) set against Git's own fast-forward, `git merge --ff-only
//! --no-overwrite-ignore`, which the engine ran in its place: for the same checkout and the same commit, the files, the
//! index, the branch and the references the engine leaves are what that merge leaves, and where that merge refuses the
//! engine moves nothing. Each case builds a checkout, copies it whole, lets Git's merge move the copy and the engine move
//! the original, and compares the two.

use std::path::Path;

use super::local_host::copy_tree;
use super::{Repo, commit_with, file_command, run, tried, write_ignored};
use crate::git::{Followed, follow_main};

/// What git prints on its standard output, whether or not it passed.
fn lenient(dir: &Path, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    String::from_utf8_lossy(&out.stdout).trim_end().to_string()
}

/// Every file, directory and link of the checkout but git's own directories, each with what makes it what it is: a
/// file's bytes and whether it is executable, a link's target.
fn snapshot(root: &Path) -> Vec<String> {
    fn walk(root: &Path, at: &Path, out: &mut Vec<String>) {
        use std::os::unix::fs::PermissionsExt;
        let mut paths: Vec<_> = std::fs::read_dir(at)
            .expect("the directory is read")
            .map(|entry| entry.expect("an entry").path())
            .collect();
        paths.sort();
        for path in paths {
            if path.file_name().is_some_and(|name| name == ".git") {
                continue;
            }
            let name = path.strip_prefix(root).expect("under the root").display().to_string();
            let meta = std::fs::symlink_metadata(&path).expect("the entry's kind");
            if meta.file_type().is_symlink() {
                let target = std::fs::read_link(&path).expect("the link is read");
                out.push(format!("{name} -> {}", target.display()));
            } else if meta.is_dir() {
                out.push(format!("{name}/"));
                walk(root, &path, out);
            } else {
                let executable = meta.permissions().mode() & 0o111 != 0;
                let bytes = std::fs::read(&path).expect("the file is read");
                out.push(format!("{name} executable={executable}: {bytes:?}"));
            }
        }
    }
    let mut out = Vec::new();
    walk(root, root, &mut out);
    out
}

/// What a move of main leaves in a checkout: its files, `HEAD` and its branch, `ORIG_HEAD`, every reference, the index
/// with its flags and what the status says of it, the ignored files among it. One start of `status` says `HEAD`, the
/// branch and the status together.
fn state(dir: &Path) -> String {
    format!(
        "{}\nORIG_HEAD {}\n{}\n{}\n{}",
        snapshot(dir).join("\n"),
        lenient(dir, &["rev-parse", "-q", "--verify", "ORIG_HEAD"]),
        run(dir, &["for-each-ref", "--format=%(refname) %(objectname)"]),
        run(dir, &["ls-files", "-t", "--stage"]),
        run(dir, &["status", "--porcelain=v2", "--branch", "--ignored"]),
    )
}

/// Nothing of an update is left in the checkout's git directory: no reservation of the index, no index being written,
/// no directory the move was prepared in.
fn leaves_nothing(dir: &Path) {
    for entry in std::fs::read_dir(dir.join(".git")).expect("the git directory is read") {
        let name = entry.expect("an entry").file_name().to_string_lossy().into_owned();
        assert!(
            !name.starts_with("index.") && !name.starts_with("wf-agents"),
            "the update left {name}"
        );
    }
}

/// Writes the file, and the directories it is in.
fn put(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("a file is in a directory")).expect("the directories are made");
    std::fs::write(path, text).expect("the file is written");
}

/// Commits every change of the checkout.
fn commit_all(dir: &Path, message: &str) {
    run(dir, &["add", "-A"]);
    run(dir, &["commit", "-q", "-m", message]);
}

/// Ignores the pattern by the repository's own exclude list, as `write_ignored` does for a file it writes.
fn exclude(dir: &Path, pattern: &str) {
    use std::io::Write;
    let info = dir.join(".git/info");
    std::fs::create_dir_all(&info).unwrap();
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(info.join("exclude"))
        .unwrap();
    writeln!(file, "\n{pattern}").unwrap();
}

/// A commit on main's head made by `make` on a branch of its own, and the checkout back on main; gives the commit.
fn on_fetched(dir: &Path, make: impl FnOnce(&Path)) -> String {
    run(dir, &["switch", "-q", "-c", "fetched"]);
    make(dir);
    let head = run(dir, &["rev-parse", "HEAD"]);
    run(dir, &["switch", "-q", "main"]);
    head
}

/// Builds a checkout with `base` committed on main, a commit `target` makes on the branch `fetched`, which holds main
/// (so that main's checkout is not touched where it can be made without it), and what `owner` then does to the
/// checkout. Copies the checkout and moves the copy by Git's own fast-forward and the original by the engine's follow.
/// Where Git's passed, the engine must have moved main and left what Git left; where it refused, the engine must have
/// left the checkout exactly as it was, said by `Followed::Left`. `direct` says what Git's move must do, where the case
/// is one that is known: a case whose Git result is `None` is compared either way. Gives whether Git's move, and so the
/// engine's, was made.
async fn compare(
    repo: &Repo,
    base: impl FnOnce(&Path),
    target: impl FnOnce(&Path) -> String,
    owner: impl FnOnce(&Path),
    direct: Option<bool>,
) -> bool {
    let dir = repo.project.repo.clone();
    base(&dir);
    let head = target(&dir);
    owner(&dir);
    let copy = repo.data.join("direct");
    copy_tree(&dir, &copy);
    let (passed, said) = tried(
        &copy,
        &["merge", "--ff-only", "--quiet", "--no-overwrite-ignore", &head],
    );
    if let Some(expected) = direct {
        assert_eq!(passed, expected, "Git's own fast-forward: {said}");
    }

    // Read before the move, and only where it is to be refused: a move that is made is compared with Git's.
    let before = (!passed).then(|| state(&dir));

    let followed = follow_main(&repo.project, &head).await;

    leaves_nothing(&dir);
    if passed {
        assert_eq!(followed, Ok(Followed::Moved), "Git's fast-forward moved main");
        assert_eq!(run(&dir, &["rev-parse", "refs/heads/main"]), head);
        assert_eq!(
            state(&dir),
            state(&copy),
            "the checkout is what Git's fast-forward leaves"
        );
    } else {
        assert!(
            matches!(followed, Ok(Followed::Left(_))),
            "Git's fast-forward refused ({said}), so main is left: {followed:?}"
        );
        assert_eq!(Some(state(&dir)), before, "a move that is refused changes nothing");
    }
    passed
}

/// A case with nothing to add to a plain checkout of main with a commit `target` makes on a branch.
async fn plain(
    repo: &Repo,
    base: impl FnOnce(&Path),
    target: impl FnOnce(&Path),
    owner: impl FnOnce(&Path),
    direct: Option<bool>,
) -> bool {
    compare(repo, base, |dir| on_fetched(dir, target), owner, direct).await
}

// Modes, links, renames, removals and nested new directories are written as a fast-forward writes them, with an ignored
// file the removal's directory keeps. Fails where the write leaves another mode, link, tree or index entry.
#[tokio::test]
async fn modes_links_renames_and_removals_are_written_as_a_fast_forward_writes_them() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            put(dir, "bin.sh", "echo hi\n");
            put(dir, "old/gone.txt", "Gone.\n");
            put(dir, "docs/readme.txt", "Read.\n");
            commit_all(dir, "Base");
        },
        |dir| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("bin.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::remove_file(dir.join("old/gone.txt")).unwrap();
            std::fs::rename(dir.join("docs/readme.txt"), dir.join("docs/README.md")).unwrap();
            std::os::unix::fs::symlink("docs/README.md", dir.join("latest")).unwrap();
            put(dir, "deep/a/b/c.txt", "Deep.\n");
            commit_all(dir, "Target");
        },
        |dir| write_ignored(dir, "old/keep.log", "Mine.\n"),
        Some(true),
    )
    .await;
}

// A setting of the checkout that reads the file mode, `core.fileMode=false`, is read by the write as it is by Git's.
#[tokio::test]
async fn a_checkout_that_ignores_the_file_mode_gets_the_files_a_fast_forward_gives() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            put(dir, "bin.sh", "echo hi\n");
            commit_all(dir, "Base");
        },
        |dir| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(dir.join("bin.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
            put(dir, "run.sh", "echo run\n");
            commit_all(dir, "Target");
        },
        |dir| {
            run(dir, &["config", "core.fileMode", "false"]);
        },
        Some(true),
    )
    .await;
}

// A directory the target turns into a file, and a file it turns into a directory, are written as Git writes them.
#[tokio::test]
async fn a_directory_that_becomes_a_file_is_written_as_a_fast_forward_writes_it() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            put(dir, "thing/inner.txt", "Inner.\n");
            commit_all(dir, "Base");
        },
        |dir| {
            std::fs::remove_dir_all(dir.join("thing")).unwrap();
            put(dir, "thing", "Now a file.\n");
            commit_all(dir, "Target");
        },
        |_| (),
        Some(true),
    )
    .await;
}

#[tokio::test]
async fn a_file_that_becomes_a_directory_is_written_as_a_fast_forward_writes_it() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            put(dir, "thing", "A file.\n");
            commit_all(dir, "Base");
        },
        |dir| {
            std::fs::remove_file(dir.join("thing")).unwrap();
            put(dir, "thing/inner.txt", "Inner.\n");
            commit_all(dir, "Target");
        },
        |_| (),
        Some(true),
    )
    .await;
}

// An ignored file in the directory the target turns into a file is not lost: Git's merge and the engine's move both
// leave it or both refuse.
#[tokio::test]
async fn an_ignored_file_in_a_directory_that_becomes_a_file_is_kept_or_refused_as_a_fast_forward_does() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            put(dir, "thing/inner.txt", "Inner.\n");
            commit_all(dir, "Base");
        },
        |dir| {
            std::fs::remove_dir_all(dir.join("thing")).unwrap();
            put(dir, "thing", "Now a file.\n");
            commit_all(dir, "Target");
        },
        |dir| write_ignored(dir, "thing/cache.tmp", "Mine.\n"),
        None,
    )
    .await;
    let dir = &repo.project.repo;
    assert_eq!(
        std::fs::read_to_string(dir.join("thing/cache.tmp")).expect("the ignored file is kept"),
        "Mine.\n"
    );
}

// An ignored directory where the target adds a file of that name, and an ignored file where it adds a directory of that
// name, are refused as Git's merge refuses them, with every byte of the checkout as it was.
#[tokio::test]
async fn an_ignored_directory_where_the_target_adds_a_file_is_refused_as_a_fast_forward_refuses_it() {
    let repo = Repo::new("true");
    let moved = plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "out", "A file.\n");
            commit_all(dir, "Target");
        },
        |dir| {
            std::fs::create_dir(dir.join("out")).unwrap();
            write_ignored(dir, "out/x.log", "Mine.\n");
        },
        None,
    )
    .await;
    assert!(!moved, "the file would take the place of what the owner keeps");
}

#[tokio::test]
async fn an_ignored_file_where_the_target_adds_a_directory_is_refused_as_a_fast_forward_refuses_it() {
    let repo = Repo::new("true");
    let moved = plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "docs/x.txt", "In a directory.\n");
            commit_all(dir, "Target");
        },
        |dir| write_ignored(dir, "docs", "Mine.\n"),
        None,
    )
    .await;
    assert!(!moved, "the directory would take the place of the owner's file");
}

// A file git does not track and does not ignore, in the way of a file the target adds, is refused whatever it holds, the
// bytes the target writes included.
#[tokio::test]
async fn an_untracked_file_in_the_way_is_refused_as_a_fast_forward_refuses_it() {
    an_untracked_file_in_the_way(false).await;
}

// The same where the file holds the bytes the target writes.
#[tokio::test]
async fn an_untracked_file_with_the_bytes_the_target_writes_is_treated_as_a_fast_forward_treats_it() {
    an_untracked_file_in_the_way(true).await;
}

async fn an_untracked_file_in_the_way(same: bool) {
    let held = if same { "Sunny.\n" } else { "Mine.\n" };
    let repo = Repo::new("true");
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "weather.txt", "Sunny.\n");
            commit_all(dir, "Target");
        },
        |dir| put(dir, "weather.txt", held),
        (!same).then_some(false),
    )
    .await;
    assert_eq!(
        std::fs::read_to_string(repo.project.repo.join("weather.txt")).unwrap(),
        held
    );
}

// The target's own `.gitignore`, which does not yet apply to the owner's file, does not make that file ignored and
// overwritable: it is in the way of a file the target adds, as it is for Git's merge.
#[tokio::test]
async fn a_file_the_incoming_gitignore_would_ignore_is_treated_as_a_fast_forward_treats_it() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, ".gitignore", "scratch.txt\n");
            put(dir, "scratch.txt", "From the target.\n");
            run(dir, &["add", "-f", "scratch.txt"]);
            commit_all(dir, "Target");
        },
        |dir| put(dir, "scratch.txt", "Mine.\n"),
        None,
    )
    .await;
}

// Nothing is written through a link of the checkout: an untracked link, ignored or not, where the target adds a
// directory of that name is in the way, and what it leads to is never written. Fails where the write follows the link,
// which puts a file in the directory outside the checkout.
#[tokio::test]
async fn nothing_is_written_through_an_untracked_link_of_the_checkout() {
    nothing_is_written_through_a_link(false).await;
}

#[tokio::test]
async fn nothing_is_written_through_an_ignored_link_of_the_checkout() {
    nothing_is_written_through_a_link(true).await;
}

async fn nothing_is_written_through_a_link(ignored: bool) {
    {
        let repo = Repo::new("true");
        let outside = repo.data.join("outside");
        std::fs::create_dir(&outside).unwrap();
        let led_to = outside.clone();
        plain(
            &repo,
            |_| (),
            |dir| {
                put(dir, "via/pwn.txt", "Written.\n");
                commit_all(dir, "Target");
            },
            move |dir| {
                std::os::unix::fs::symlink(&led_to, dir.join("via")).unwrap();
                if ignored {
                    exclude(dir, "/via");
                }
            },
            None,
        )
        .await;
        assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0, "ignored: {ignored}");
    }
}

// The rules that decide how a file is written are read as Git's merge reads them: a rule of the target's own, one of the
// repository's `info/attributes`, an untracked or ignored file of a directory, and the file `core.attributesFile`
// names; so are the settings that turn them on. Each fails where the write is made without the rule, which leaves the
// line ending the commit holds.
#[tokio::test]
async fn attributes_the_target_commits_decide_the_files_it_writes_as_in_a_fast_forward() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, ".gitattributes", "*.txt text eol=crlf\n");
            put(dir, "new.txt", "Sunny.\n");
            commit_all(dir, "Target");
        },
        |_| (),
        Some(true),
    )
    .await;
}

#[tokio::test]
async fn the_attributes_of_the_checkouts_git_directory_decide_the_files_written_as_in_a_fast_forward() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "new.txt", "Sunny.\n");
            commit_all(dir, "Target");
        },
        |dir| std::fs::write(dir.join(".git/info/attributes"), "*.txt text eol=crlf\n").unwrap(),
        Some(true),
    )
    .await;
    assert_eq!(
        std::fs::read(repo.project.repo.join("new.txt")).unwrap(),
        b"Sunny.\r\n".to_vec()
    );
}

#[tokio::test]
async fn an_untracked_attributes_file_of_a_directory_decides_the_files_written_as_in_a_fast_forward() {
    a_directorys_attributes_file_decides_the_files_written(false).await;
}

#[tokio::test]
async fn an_ignored_attributes_file_of_a_directory_decides_the_files_written_as_in_a_fast_forward() {
    a_directorys_attributes_file_decides_the_files_written(true).await;
}

async fn a_directorys_attributes_file_decides_the_files_written(ignored: bool) {
    {
        let repo = Repo::new("true");
        plain(
            &repo,
            |dir| {
                put(dir, "sub/keep.txt", "Kept.\n");
                commit_all(dir, "Base");
            },
            |dir| {
                put(dir, "sub/n.txt", "Sunny.\n");
                commit_all(dir, "Target");
            },
            |dir| {
                put(dir, "sub/.gitattributes", "*.txt text eol=crlf\n");
                if ignored {
                    exclude(dir, "/sub/.gitattributes");
                }
            },
            Some(true),
        )
        .await;
        assert_eq!(
            std::fs::read(repo.project.repo.join("sub/n.txt")).unwrap(),
            b"Sunny.\r\n".to_vec(),
            "ignored: {ignored}"
        );
    }
}

#[tokio::test]
async fn the_file_core_attributes_file_names_decides_the_files_written_as_in_a_fast_forward() {
    let repo = Repo::new("true");
    let rules = repo.data.join("rules");
    std::fs::write(&rules, "*.txt text eol=crlf\n").unwrap();
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "new.txt", "Sunny.\n");
            commit_all(dir, "Target");
        },
        move |dir| {
            run(dir, &["config", "core.attributesFile", &rules.display().to_string()]);
        },
        Some(true),
    )
    .await;
    assert_eq!(
        std::fs::read(repo.project.repo.join("new.txt")).unwrap(),
        b"Sunny.\r\n".to_vec()
    );
}

#[tokio::test]
async fn core_autocrlf_decides_the_files_written_as_in_a_fast_forward() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "new.txt", "Sunny.\n");
            commit_all(dir, "Target");
        },
        |dir| {
            run(dir, &["config", "core.autocrlf", "true"]);
        },
        Some(true),
    )
    .await;
    assert_eq!(
        std::fs::read(repo.project.repo.join("new.txt")).unwrap(),
        b"Sunny.\r\n".to_vec()
    );
}

// A smudge filter the repository allows is run on the files written, as Git's merge runs it.
#[tokio::test]
async fn a_smudge_filter_of_the_checkout_converts_the_files_written_as_in_a_fast_forward() {
    let mut repo = Repo::new("true");
    repo.project.allowed_config.push("filter.*".into());
    plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "x.up", "hello\n");
            commit_all(dir, "Target");
        },
        |dir| {
            std::fs::write(dir.join(".git/info/attributes"), "*.up filter=up\n").unwrap();
            run(dir, &["config", "filter.up.smudge", "tr a-z A-Z"]);
            run(dir, &["config", "filter.up.clean", "tr A-Z a-z"]);
        },
        Some(true),
    )
    .await;
    assert_eq!(
        std::fs::read_to_string(repo.project.repo.join("x.up")).unwrap(),
        "HELLO\n"
    );
}

/// A case in a sparse checkout of this mode, `cone`, `sparse-index` or `non-cone`, selecting `show` and the root's files
/// but not `hide`: the target changes, adds and removes files in both directories, so that the files written are those
/// the selection names, and the index records the rest.
async fn a_sparse_checkout_is_moved_as_a_fast_forward_moves_it(mode: &str) {
    let mut repo = Repo::new("true");
    // Git sets `extensions.worktreeConfig` for any sparse checkout, which a project has to allow.
    repo.project.allowed_config.push("extensions.worktreeconfig".into());
    plain(
        &repo,
        |dir| {
            put(dir, "show/old.txt", "Old.\n");
            put(dir, "show/mod.txt", "Old.\n");
            put(dir, "hide/old.txt", "Old.\n");
            commit_all(dir, "Base");
        },
        |dir| {
            use std::os::unix::fs::PermissionsExt;
            put(dir, "show/new.txt", "New.\n");
            put(dir, "hide/new.txt", "New.\n");
            put(dir, "hide/old.txt", "Changed.\n");
            put(dir, "show/mod.txt", "Changed.\n");
            std::fs::remove_file(dir.join("show/old.txt")).unwrap();
            put(dir, "hide/run.sh", "echo run\n");
            std::fs::set_permissions(dir.join("hide/run.sh"), std::fs::Permissions::from_mode(0o755)).unwrap();
            commit_all(dir, "Target");
        },
        |dir| {
            match mode {
                "cone" => {
                    run(dir, &["sparse-checkout", "init", "--cone"]);
                    run(dir, &["sparse-checkout", "set", "show"]);
                }
                "sparse-index" => {
                    run(dir, &["sparse-checkout", "init", "--cone", "--sparse-index"]);
                    run(dir, &["sparse-checkout", "set", "show"]);
                }
                "non-cone" => {
                    run(dir, &["sparse-checkout", "set", "--no-cone", "/greeting.txt", "/show/"]);
                }
                other => panic!("no sparse checkout mode {other}"),
            }
            assert!(!dir.join("hide").exists(), "{mode}: the checkout is sparse");
        },
        Some(true),
    )
    .await;
    let dir = &repo.project.repo;
    assert!(
        !dir.join("hide").exists(),
        "{mode}: what the selection leaves out is not written"
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("show/new.txt")).unwrap(),
        "New.\n",
        "{mode}"
    );
}

#[tokio::test]
async fn a_cone_sparse_checkout_is_moved_as_a_fast_forward_moves_it() {
    a_sparse_checkout_is_moved_as_a_fast_forward_moves_it("cone").await;
}

#[tokio::test]
async fn a_sparse_checkout_with_a_sparse_index_is_moved_as_a_fast_forward_moves_it() {
    a_sparse_checkout_is_moved_as_a_fast_forward_moves_it("sparse-index").await;
}

#[tokio::test]
async fn a_non_cone_sparse_checkout_is_moved_as_a_fast_forward_moves_it() {
    a_sparse_checkout_is_moved_as_a_fast_forward_moves_it("non-cone").await;
}

// The same in a repository of SHA-256 objects and in one whose references are in reftable, where main is moved and
// where an ignored file is in the way. A git that cannot make one fails these tests.
async fn a_repository_made_another_way_is_moved_as_a_fast_forward_moves_it(repo: Repo) {
    let target = |dir: &Path| {
        put(dir, "notes", "From the target.\n");
        commit_all(dir, "Target");
    };
    let moved = plain(&repo, |_| (), target, |_| (), Some(true)).await;
    assert!(moved);
}

async fn a_repository_made_another_way_keeps_an_ignored_file_in_the_way(repo: Repo) {
    let moved = plain(
        &repo,
        |_| (),
        |dir| {
            put(dir, "notes", "From the target.\n");
            commit_all(dir, "Target");
        },
        |dir| write_ignored(dir, "notes", "Mine.\n"),
        Some(false),
    )
    .await;
    assert!(!moved);
    assert_eq!(
        std::fs::read_to_string(repo.project.repo.join("notes")).unwrap(),
        "Mine.\n"
    );
}

#[tokio::test]
async fn a_sha256_repository_is_moved_as_a_fast_forward_moves_it() {
    a_repository_made_another_way_is_moved_as_a_fast_forward_moves_it(Repo::initialized(
        "true",
        "sha256",
        &["--object-format=sha256"],
    ))
    .await;
}

#[tokio::test]
async fn a_sha256_repository_keeps_an_ignored_file_in_the_way_of_the_move() {
    a_repository_made_another_way_keeps_an_ignored_file_in_the_way(Repo::initialized(
        "true",
        "sha256",
        &["--object-format=sha256"],
    ))
    .await;
}

#[tokio::test]
async fn a_reftable_repository_is_moved_as_a_fast_forward_moves_it() {
    a_repository_made_another_way_is_moved_as_a_fast_forward_moves_it(Repo::initialized(
        "true",
        "reftable",
        &["--ref-format=reftable"],
    ))
    .await;
}

#[tokio::test]
async fn a_reftable_repository_keeps_an_ignored_file_in_the_way_of_the_move() {
    a_repository_made_another_way_keeps_an_ignored_file_in_the_way(Repo::initialized(
        "true",
        "reftable",
        &["--ref-format=reftable"],
    ))
    .await;
}

// A split index stays a split index the owner's repository reads, with the files and entries Git's merge gives.
#[tokio::test]
async fn a_split_index_is_moved_as_a_fast_forward_moves_it() {
    let repo = Repo::new("true");
    plain(
        &repo,
        |dir| {
            for number in 0..40 {
                put(dir, &format!("f{number}.txt"), "One.\n");
            }
            commit_all(dir, "Forty files");
        },
        |dir| {
            for number in 0..15 {
                put(dir, &format!("f{number}.txt"), "Two.\n");
            }
            for number in 0..25 {
                put(dir, &format!("g{number}.txt"), "New.\n");
            }
            commit_all(dir, "Forty changes");
        },
        |dir| {
            run(dir, &["config", "core.splitIndex", "true"]);
            run(dir, &["config", "splitIndex.maxPercentChange", "0"]);
            run(dir, &["update-index", "--split-index"]);
            run(dir, &["status", "--porcelain"]);
            assert!(
                !run(dir, &["rev-parse", "--shared-index-path"]).is_empty(),
                "the index is split"
            );
        },
        Some(true),
    )
    .await;
    let dir = &repo.project.repo;
    let shared = run(dir, &["rev-parse", "--shared-index-path"]);
    assert!(
        !shared.is_empty() && dir.join(&shared).is_file(),
        "the index is split on a base the repository holds: {shared:?}"
    );
}

// A target that moves the submodule's record, adds a file and moves nothing else: the submodule's files are the
// submodule's. Where the checkout holds the submodule at the recorded commit, off it, off it with a change of its own,
// and as an empty directory a clone with no submodules leaves, the move is Git's, or is refused as Git refuses it. The
// owner's change is made with the submodule's second commit.
async fn the_record_of_a_submodule_moves(owner: impl FnOnce(&Path, &str), direct: Option<bool>) -> bool {
    let (repo, _, second) = Repo::with_a_submodule("true");
    let moved = compare(
        &repo,
        |_| (),
        |dir| {
            let changes = format!("M 160000 {second} lib\n{}", file_command("weather.txt", "Sunny.\n"));
            commit_with(dir, "fetched", &changes)
        },
        |dir| owner(dir, &second),
        direct,
    )
    .await;
    if moved {
        let dir = &repo.project.repo;
        assert_eq!(
            run(dir, &["ls-tree", "HEAD", "lib"]),
            run(dir, &["ls-tree", "refs/heads/fetched", "lib"])
        );
        assert_eq!(std::fs::read_to_string(dir.join("weather.txt")).unwrap(), "Sunny.\n");
    }
    moved
}

#[tokio::test]
async fn the_record_of_a_submodule_at_its_recorded_commit_moves_as_a_fast_forward_moves_it() {
    let moved = the_record_of_a_submodule_moves(|_, _| (), Some(true)).await;
    assert!(moved);
}

#[tokio::test]
async fn the_record_of_a_submodule_that_is_an_empty_directory_moves_as_a_fast_forward_moves_it() {
    let moved = the_record_of_a_submodule_moves(
        |dir, _| {
            std::fs::remove_dir_all(dir.join("lib")).unwrap();
            std::fs::create_dir(dir.join("lib")).unwrap();
        },
        Some(true),
    )
    .await;
    assert!(moved);
}

#[tokio::test]
async fn the_record_of_a_submodule_off_its_commit_with_a_change_moves_or_is_refused_as_a_fast_forward_is() {
    the_record_of_a_submodule_moves(
        |dir, second| {
            let lib = dir.join("lib");
            run(&lib, &["checkout", "-q", second]);
            std::fs::write(lib.join("x.txt"), "Changed in the submodule.\n").unwrap();
        },
        None,
    )
    .await;
}

#[tokio::test]
async fn the_record_of_a_submodule_off_its_commit_moves_or_is_refused_as_a_fast_forward_is() {
    the_record_of_a_submodule_moves(
        |dir, second| {
            run(&dir.join("lib"), &["checkout", "-q", second]);
        },
        None,
    )
    .await;
}

// A submodule the target removes, one it replaces by a file of that name, and a new one it adds, where the directory of
// the submodule holds its own repository: the checkout is what Git's merge leaves, or is as it was where Git refuses.
#[tokio::test]
async fn a_submodule_the_target_removes_is_removed_or_refused_as_a_fast_forward_does() {
    let (repo, _, _) = Repo::with_a_submodule("true");
    compare(
        &repo,
        |_| (),
        |dir| commit_with(dir, "fetched", "D lib\n"),
        |_| (),
        None,
    )
    .await;
}

#[tokio::test]
async fn a_submodule_the_target_replaces_by_a_file_is_replaced_or_refused_as_a_fast_forward_does() {
    let (repo, _, _) = Repo::with_a_submodule("true");
    compare(
        &repo,
        |_| (),
        |dir| {
            let changes = format!("D lib\n{}", file_command("lib", "Now a file.\n"));
            commit_with(dir, "fetched", &changes)
        },
        |_| (),
        None,
    )
    .await;
}

#[tokio::test]
async fn a_submodule_the_target_adds_is_added_as_a_fast_forward_adds_it() {
    let (repo, _, second) = Repo::with_a_submodule("true");
    compare(
        &repo,
        |_| (),
        |dir| commit_with(dir, "fetched", &format!("M 160000 {second} lib2\n")),
        |_| (),
        Some(true),
    )
    .await;
}
