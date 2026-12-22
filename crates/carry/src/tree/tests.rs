//! The tree's versions against a work's branch in a repository made for each test. Each test makes a repository of a few
//! commits and runs a few git commands, in well under a second.

use std::path::Path;

use store::WorkNumber;

use super::*;
use crate::git::tests::{Repo, run};

const WORK: WorkNumber = WorkNumber(1);

/// Writes the file, in a directory of the worktree where it names one, commits it, and gives the commit.
fn write(dir: &Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("a directory")).expect("the directory is made");
    std::fs::write(&path, text).expect("the file is written");
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", &format!("Write {file}")]);
    run(dir, &["rev-parse", "HEAD"])
}

/// Removes the path, commits that, and gives the commit.
fn remove(dir: &Path, path: &str) -> String {
    run(dir, &["rm", "-q", "-r", path]);
    run(dir, &["commit", "-q", "-m", &format!("Remove {path}")]);
    run(dir, &["rev-parse", "HEAD"])
}

/// A started work.
async fn started() -> (Repo, Place) {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    (repo, started.place)
}

/// What the look at the forms of the design tree says of the work's change against main as `main` names it, made as an
/// act makes it: the repository's configuration refused, and where the branch left main read, first.
async fn against(
    project: &crate::settings::Project,
    place: &Place,
    main: &str,
    rules: &Tree,
    commit: &str,
) -> Result<Vec<String>, String> {
    git::configuration(project, place).await?;
    let base = git::git(Git::Read, &place.dir, &["merge-base", main, &place.reference()]).await?;
    unformed(place, &base, "design/", rules, commit).await
}

/// The looks at a work's branch for the tree's block, each against the latest version, as the looks before it left it.
#[derive(Default)]
struct Looks {
    last: Option<String>,
}

impl Looks {
    /// Looks at the branch, and gives the content of the new version it makes, where it makes one.
    async fn next(&mut self, place: &Place) -> Option<String> {
        let names = [
            format!("{}^{{commit}}", place.reference()),
            at_head(&place.reference(), "design/"),
        ];
        let found = crate::git::objects(&place.dir, &names).await.unwrap();
        let head = found[0].clone().expect("the branch has a head");
        let new = read(&head, found[1].as_deref(), self.last.as_deref());
        if new.is_some() {
            self.last = new.clone();
        }
        new
    }
}

/// The content a version of the work's branch at its head has, where it has a design tree.
fn content(place: &Place) -> String {
    let branch = place.reference();
    let tree = run(&place.dir, &["rev-parse", &format!("{branch}:design")]);
    format!("{} {tree}", run(&place.dir, &["rev-parse", &branch]))
}

#[tokio::test]
async fn a_branch_with_no_design_tree_makes_no_version() {
    let (_repo, place) = started().await;
    assert_eq!(Looks::default().next(&place).await, None);
}

#[tokio::test]
async fn a_fork_lists_and_reads_only_regular_files_of_the_recorded_tree() {
    let (repo, place) = started().await;
    let dir = &place.dir;
    write(dir, "design/decisions/engine/a.md", "original\n");
    write(dir, "design/decisions/engine_extra/b.md", "sibling\n");
    write(dir, "outside.md", "outside\n");
    std::os::unix::fs::symlink("../../../outside.md", dir.join("design/decisions/engine/link.md")).unwrap();
    run(dir, &["add", "design/decisions/engine/link.md"]);
    run(dir, &["commit", "-m", "Keep a link"]);
    let original = content(&place);
    write(dir, "design/decisions/engine/a.md", "later\n");
    write(dir, "design/decisions/engine/new.md", "later only\n");
    git::remove(&repo.project, &place).await.unwrap();

    let repository = &repo.project.repo;
    let tree = historical::Historical::open(repository, &original, &["decisions/".to_owned()])
        .await
        .unwrap();
    let given = tree
        .read(
            repository,
            &[
                "design/decisions/engine/",
                "design/decisions/engine/a.md",
                "design/decisions/engine/new.md",
                "design/decisions/engine/link.md",
                "design/decisions/engine/../../../outside.md",
                "outside.md",
                "design/decisions/engine//a.md",
                "HEAD:design/decisions/engine/a.md",
            ],
        )
        .await;
    assert_eq!(
        given,
        [
            Ok("design/decisions/engine/a.md".to_owned()),
            Ok("original\n".to_owned()),
            Err(historical::Refused::Path),
            Err(historical::Refused::Path),
            Err(historical::Refused::Path),
            Err(historical::Refused::Path),
            Err(historical::Refused::Path),
            Err(historical::Refused::Path),
        ]
    );

    let (commit, _) = original.split_once(' ').unwrap();
    let wrong_tree = format!("{commit} {}", "0".repeat(commit.len()));
    let bad = historical::Historical::open(repository, &wrong_tree, &["decisions/".into()]).await;
    assert!(bad.unwrap_err().contains("no directory"));
}

// The same tree at two paths leaves no one directory to read, and a blob the repository lost is said lost: neither
// is taken from elsewhere.
#[tokio::test]
async fn a_tree_at_two_paths_or_with_a_lost_object_is_not_read() {
    let (repo, place) = started().await;
    let dir = &place.dir;
    write(dir, "design/decisions/a.md", "only here\n");
    let version = content(&place);
    let repository = &repo.project.repo;
    let kinds = ["decisions/".to_owned()];
    let blob = run(dir, &["rev-parse", "HEAD:design/decisions/a.md"]);
    let tree = historical::Historical::open(repository, &version, &kinds)
        .await
        .unwrap();
    let common = run(dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"]);
    std::fs::remove_file(Path::new(&common).join("objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    assert_eq!(
        tree.read(repository, &["design/decisions/a.md"]).await,
        [Err(historical::Refused::Object)]
    );

    write(dir, "design/decisions/a.md", "twice\n");
    write(dir, "copy/decisions/a.md", "twice\n");
    let twice = content(&place);
    let refused = historical::Historical::open(repository, &twice, &kinds).await;
    assert!(refused.unwrap_err().contains("more than one path"));
}

#[tokio::test]
async fn the_first_look_at_a_design_tree_makes_a_version_of_the_commit_and_the_tree_and_the_next_makes_none() {
    let (_repo, place) = started().await;
    let mut looks = Looks::default();
    write(&place.dir, "design/a.md", "One.\n");
    assert_eq!(looks.next(&place).await, Some(content(&place)));
    assert_eq!(looks.next(&place).await, None, "nothing changed since");
}

#[tokio::test]
async fn a_commit_that_leaves_the_design_tree_as_it_was_makes_no_version() {
    let (_repo, place) = started().await;
    let mut looks = Looks::default();
    write(&place.dir, "design/a.md", "One.\n");
    looks.next(&place).await;
    write(&place.dir, "other.txt", "Elsewhere.\n");
    assert_eq!(looks.next(&place).await, None);
    write(&place.dir, "design/a.md", "Two.\n");
    assert_eq!(looks.next(&place).await, Some(content(&place)));
}

#[tokio::test]
async fn a_tree_put_back_as_an_earlier_version_had_it_is_a_new_version_after_the_last() {
    let (_repo, place) = started().await;
    let mut looks = Looks::default();
    write(&place.dir, "design/a.md", "One.\n");
    looks.next(&place).await;
    write(&place.dir, "design/a.md", "Two.\n");
    looks.next(&place).await;
    write(&place.dir, "design/a.md", "One.\n");
    assert_eq!(looks.next(&place).await, Some(content(&place)));
}

#[tokio::test]
async fn a_branch_that_removes_its_design_tree_makes_a_version_and_one_that_never_had_it_makes_none() {
    let (_repo, place) = started().await;
    let mut looks = Looks::default();
    write(&place.dir, "design/a.md", "One.\n");
    looks.next(&place).await;
    let removed = remove(&place.dir, "design");
    assert_eq!(looks.next(&place).await, Some(format!("{removed} -")));
    assert_eq!(looks.next(&place).await, None, "it is gone still");
    write(&place.dir, "design/a.md", "One.\n");
    assert_eq!(looks.next(&place).await, Some(content(&place)));
}

#[tokio::test]
async fn the_look_is_at_the_work_s_branch_and_not_at_what_the_worktree_has_checked_out() {
    let (_repo, place) = started().await;
    let start = run(&place.dir, &["rev-parse", "HEAD"]);
    write(&place.dir, "design/a.md", "One.\n");
    let on_the_branch = content(&place);
    run(&place.dir, &["checkout", "-q", "--detach", &start]);
    assert_eq!(Looks::default().next(&place).await, Some(on_the_branch));
}

/// The content of the tree's version at each of these commits.
fn versions(dir: &Path, commits: &[&str]) -> Vec<String> {
    (commits.iter())
        .map(|commit| {
            let tree = run(dir, &["rev-parse", &format!("{commit}:design")]);
            format!("{commit} {tree}")
        })
        .collect()
}

#[tokio::test]
async fn the_files_that_changed_between_two_versions_are_those_the_diff_of_the_design_tree_gives_between_their_commits()
{
    let (_repo, place) = started().await;
    let dir = &place.dir;
    let first = write(dir, "design/a.md", "One.\n");
    write(dir, "other.txt", "Elsewhere.\n");
    let second = write(dir, "design/decisions/b.md", "Two.\n");
    let third = write(dir, "design/decisions/c.md", "Three.\n");
    let v = versions(dir, &[&first, &second, &third]);
    let files = changed(dir, "design/", &v[0], &v[2]).await.unwrap();
    assert_eq!(files, "design/decisions/b.md\ndesign/decisions/c.md");
    let given = run(dir, &["diff", "--name-only", &first, &third, "--", "design"]);
    assert_eq!(files, given);
    let later = changed(dir, "design/", &v[1], &v[2]).await.unwrap();
    assert_eq!(later, "design/decisions/c.md");
}

#[tokio::test]
async fn a_rename_and_a_deletion_are_named_by_every_path_they_touch() {
    let (repo, place) = started().await;
    let dir = &place.dir;
    let first = write(dir, "design/a.md", "One, which is long enough to be known again.\n");
    write(dir, "design/b.md", "Two, which goes.\n");
    let second = write(dir, "design/keep.md", "Three.\n");
    run(dir, &["mv", "design/a.md", "design/c.md"]);
    run(dir, &["commit", "-q", "-m", "Rename a.md"]);
    let third = remove(dir, "design/b.md");
    let v = versions(dir, &[&first, &second, &third]);
    // A round entered again is given these files as it starts, by one start of git, as `crate::git::tests::starts`
    // counts an operation's.
    let (files, starts) = crate::git::tests::starts::counted(&repo, changed(dir, "design/", &v[1], &v[2])).await;
    assert_eq!(files.unwrap(), "design/a.md\ndesign/b.md\ndesign/c.md");
    crate::git::tests::starts::made(&starts, &[("git read", 1)]);
}

#[tokio::test]
async fn a_version_that_is_not_the_trees_has_no_files() {
    let (_repo, place) = started().await;
    let files = changed(&place.dir, "design/", "nothing", "not of the tree at all").await;
    assert_eq!(files.unwrap(), "");
}

/// The format of the tree this repository's own declaration gives.
fn kinds_of_this_repository() -> TreeFormat {
    TreeFormat {
        kinds: vec![
            flow::agents::EntryKind {
                kind: "principle".to_string(),
                dir: "principles/".to_string(),
            },
            flow::agents::EntryKind {
                kind: "decision".to_string(),
                dir: "decisions/".to_string(),
            },
        ],
        heading: "### {kind} {name}".to_string(),
        reference: "{kind} {name}".to_string(),
    }
}

/// The words the tests give the entries in.
fn words() -> Entries {
    Entries {
        file: "In `{path}`:".to_string(),
        gone: "{reference} is gone.".to_string(),
    }
}

/// Writes the files of a tree of two kinds, a concept's file beside its subdirectory's, and gives the commit.
fn a_tree(dir: &Path) -> String {
    write(
        dir,
        "design/decisions/flow.md",
        "# Flow\n\nWhat the flow covers.\n\n### decision b-two\nTwo.\n- rejected: an agent proposed three.\n\n\n\
         ### decision a-one\nOne.\n",
    );
    write(
        dir,
        "design/decisions/flow/engineer.md",
        "### decision c-three\nThree.\n",
    );
    write(
        dir,
        "design/principles/general.md",
        "# General\n\n### principle p-one\nA rule.\nWhy: a reason.\n",
    )
}

// What is given in place of the names: each named once, whole to the line before the next heading less its blank
// lines, the principles before the decisions as the kinds are ordered, a concept's file before its subdirectory's, and
// in a file in the file's order, whatever the order of the names, their blank lines and the white space around them.
#[tokio::test]
async fn each_entry_named_is_given_whole_once_under_its_file_in_the_order_of_the_kinds_and_then_of_the_paths() {
    let (_repo, place) = started().await;
    let commit = a_tree(&place.dir);
    let names = "decision c-three\n  decision a-one  \n\nprinciple p-one\ndecision b-two\ndecision a-one\n";
    let given = entries(
        &place.dir,
        "design/",
        &kinds_of_this_repository(),
        Some(&commit),
        names,
        &words(),
    )
    .await;
    let expected = "In `design/principles/general.md`:\n\n### principle p-one\nA rule.\nWhy: a reason.\n\n\
                    In `design/decisions/flow.md`:\n\n### decision b-two\nTwo.\n- rejected: an agent proposed three.\n\n\
                    ### decision a-one\nOne.\n\n\
                    In `design/decisions/flow/engineer.md`:\n\n### decision c-three\nThree.";
    assert_eq!(given.as_deref(), Ok(expected));
}

// The entries are read at the commit given, not at the branch's head: of two commits, each gives its own text, and an
// entry the later one removes is given in the words for a name the tree does not hold, after the entries, as a line
// that is no reference is, and as every line is where the tree has no version.
#[tokio::test]
async fn each_entry_is_given_as_the_commit_given_has_it_and_a_name_it_does_not_hold_in_the_words_for_that() {
    let (_repo, place) = started().await;
    let first = a_tree(&place.dir);
    let later = write(
        &place.dir,
        "design/decisions/flow.md",
        "# Flow\n\n### decision b-two\nTwo, changed.\n",
    );
    let format = kinds_of_this_repository();
    let names = "decision a-one\ndecision b-two\nnot a reference\n";
    let at = |commit: Option<String>| {
        let (dir, format) = (place.dir.clone(), format.clone());
        async move { entries(&dir, "design/", &format, commit.as_deref(), names, &words()).await }
    };
    let before = "In `design/decisions/flow.md`:\n\n### decision b-two\nTwo.\n- rejected: an agent proposed three.\n\n\
                  ### decision a-one\nOne.\n\nnot a reference is gone.";
    assert_eq!(at(Some(first)).await.as_deref(), Ok(before));
    let after = "In `design/decisions/flow.md`:\n\n### decision b-two\nTwo, changed.\n\ndecision a-one is gone.\n\n\
                 not a reference is gone.";
    assert_eq!(at(Some(later)).await.as_deref(), Ok(after));
    let none = "decision a-one is gone.\n\ndecision b-two is gone.\n\nnot a reference is gone.";
    assert_eq!(at(None).await.as_deref(), Ok(none));
}

// What a return that writes the names is sent back for: each line, trimmed and once, not written as a reference to an
// entry, or naming one the tree lacks, of its kind; a blank line is none.
#[tokio::test]
async fn a_line_not_written_as_a_reference_or_naming_an_entry_the_tree_lacks_of_its_kind_is_unknown() {
    let (_repo, place) = started().await;
    let commit = a_tree(&place.dir);
    let names = "decision a-one\ndecision no-such-entry\nprinciple a-one\nsee decision a-one\n\n decision a-one \n\
                 decision no-such-entry\ndecision two words\n";
    let unknown = unknown(&place.dir, "design/", &kinds_of_this_repository(), &commit, names).await;
    let expected = [
        "decision no-such-entry",
        "principle a-one",
        "see decision a-one",
        "decision two words",
    ];
    assert_eq!(unknown, Ok(expected.map(str::to_string).to_vec()));
}

/// The tree's rules as this repository gives them: the format and the words of each fault.
fn rules() -> flow::agents::Tree {
    crate::acts::writes().acts.tree
}

// The forms of the files at a commit are told in the flow's words, one line for each fault, the data they name held by
// the commit where it holds a file or a directory of that path, with or without a slash at its end, and by no path that
// is not a plain path from the repository's root, which git is not asked of. Only the files of markdown under the
// directories of the kinds are read. Well under a second alone, on a repository of a few commits, with one run of git
// for the files and one for the data; no other test holds the reading from git to the data a commit holds.
#[tokio::test]
async fn the_forms_of_the_files_at_a_commit_are_told_with_the_data_the_commit_holds() {
    let (_repo, place) = started().await;
    write(&place.dir, "research/rounds/summary.md", "Rounds.\n");
    write(&place.dir, "research/note.md", "Note.\n");
    write(
        &place.dir,
        "design/decisions/notes.txt",
        "Not a file of the tree, and in no form.\n",
    );
    let data = |path: &str| {
        format!("- rejected: an agent proposed one; the owner rejected it, because none (data: `{path}`).")
    };
    let lines: Vec<String> = [
        "research/note.md",
        "research/rounds",
        "research/rounds/",
        "research/missing.md",
        "../outside.md",
        "/etc/passwd",
    ]
    .map(data)
    .to_vec();
    let text = format!(
        "# Extra\n\nWhat the tests add.\n\n### decision keep-it\nIt holds.\n{}\n",
        lines.join("\n")
    );
    let commit = write(&place.dir, "design/decisions/extra.md", &text);
    let told = formed(&place.dir, "design/", &rules(), &commit)
        .await
        .expect("the files are read");
    let is_missing = |line: usize, path: &str| {
        format!("design/decisions/extra.md:{line}: decision keep-it: the data `{path}` is not in the repository")
    };
    assert_eq!(
        told,
        [
            is_missing(10, "research/missing.md"),
            is_missing(11, "../outside.md"),
            is_missing(12, "/etc/passwd")
        ]
    );
}

// The files of the tree are held to their forms only where the work's change against main changes the tree: a fault
// main holds is said of no work that leaves the tree alone, and of one that changes it, whatever file it changes in it,
// since a fault in the tree may be of the change in any other file of it. Well under a second alone, on a repository of
// a few commits; it catches a look made on a tree the work did not change.
#[tokio::test]
async fn the_forms_are_held_only_where_the_works_change_changes_the_tree() {
    let repo = Repo::new("true");
    let main = repo.project.repo.clone();
    write(
        &main,
        "design/decisions/faulty.md",
        "# Faulty\n\nWhat it covers.\n\n### decision keep-it\nIt holds.\n",
    );
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    let place = started.place;
    let rules = rules();
    let said = |commit: String, place: Place| {
        let (project, rules) = (repo.project.clone(), rules.clone());
        async move { against(&project, &place, "main", &rules, &commit).await }
    };
    let commit = write(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(
        said(commit, place.clone()).await,
        Ok(Vec::new()),
        "the work leaves the tree alone"
    );
    let commit = write(&place.dir, "design/decisions/other.md", "# Other\n\nWhat it covers.\n");
    let told = said(commit, place.clone()).await.expect("the tree is looked at");
    let fault = "design/decisions/faulty.md:6: decision keep-it: a decision has a `rejected` or a `replaced` line, or \
                 more, under its first line";
    assert_eq!(told, [fault]);
    let commit = remove(&place.dir, "design/decisions/other.md");
    let told = said(commit, place.clone()).await.expect("the tree is looked at");
    assert_eq!(
        told,
        Vec::<String>::new(),
        "the change to the tree is none once the file is removed"
    );
}

// Where main cannot be found to compare the work's change with, the look says why, rather than take the work as changing
// the tree or as not.
#[tokio::test]
async fn a_look_at_the_works_change_that_cannot_be_made_says_why() {
    let (repo, place) = started().await;
    let commit = write(&place.dir, "farewell.txt", "Bye.\n");
    let looked = against(&repo.project, &place, "no-such-main", &rules(), &commit).await;
    assert!(matches!(&looked, Err(why) if why.contains("merge-base")), "{looked:?}");
}

// Nothing of how an entry is found is the engine's own: a tree elsewhere, of one kind in a directory of its own, with
// its own heading and way of referring, is checked and given by those, and an entry in this repository's form in it is
// none.
#[tokio::test]
async fn a_tree_of_another_format_is_checked_and_given_by_its_own_kinds_heading_and_reference() {
    let (_repo, place) = started().await;
    write(
        &place.dir,
        "docs/tree/decisions/old.md",
        "### decision keep-it\nKept.\n",
    );
    let commit = write(
        &place.dir,
        "docs/tree/rules/a.md",
        "## rule: keep-it\nKeep it.\n## rule: drop-it\nDrop it.\n",
    );
    let format = TreeFormat {
        kinds: vec![flow::agents::EntryKind {
            kind: "rule".to_string(),
            dir: "rules".to_string(),
        }],
        heading: "## {kind}: {name}".to_string(),
        reference: "{kind} {name}".to_string(),
    };
    let names = "rule keep-it\ndecision keep-it\n";
    let unknown = unknown(&place.dir, "docs/tree", &format, &commit, names).await;
    assert_eq!(unknown, Ok(vec!["decision keep-it".to_string()]));
    let given = entries(&place.dir, "docs/tree", &format, Some(&commit), names, &words()).await;
    let expected = "In `docs/tree/rules/a.md`:\n\n## rule: keep-it\nKeep it.\n\ndecision keep-it is gone.";
    assert_eq!(given.as_deref(), Ok(expected));
}

// A look at a commit the repository does not have says why, rather than take every name as unknown or as gone.
#[tokio::test]
async fn a_look_at_the_entries_that_cannot_be_made_says_why() {
    let (_repo, place) = started().await;
    let format = kinds_of_this_repository();
    let missing = "0123456789abcdef0123456789abcdef01234567";
    let unknown = unknown(&place.dir, "design/", &format, missing, "decision a-one").await;
    assert!(unknown.is_err(), "{unknown:?}");
    let given = entries(
        &place.dir,
        "design/",
        &format,
        Some(missing),
        "decision a-one",
        &words(),
    )
    .await;
    assert!(given.is_err(), "{given:?}");
}

// The files of a commit are read as git-cat-file(1) says `--batch` writes them ("BATCH OUTPUT": `<oid> SP <type> SP
// <size> LF <contents> LF` for each object, `<object> SP missing LF` for one it does not find): in the order asked, an
// empty file as empty, a path the commit lacks as none, and a file whose text looks like such a header, or whose path
// holds a space, as its own bytes, each object after it read from where the one before ends. A path that holds a line
// break, which that input cannot carry, is refused.
//
// Alone it takes 0.07 s in CI. It is the only test that holds the framing of `--batch` against git's own words, where
// the tests of the entries pass with any reading that happens to fit the files they write; five paths are the fewest
// that put an empty file, a missing one and a header-like one each between two others.
#[tokio::test]
async fn the_files_of_a_commit_are_read_in_one_batch_as_git_frames_them_an_empty_or_missing_one_or_one_like_a_header() {
    let (_repo, place) = started().await;
    let like_a_header = "0123456789abcdef0123456789abcdef01234567 blob 3\nabc\n\nHEAD:t/x.md missing\n";
    write(&place.dir, "t/empty.md", "");
    write(&place.dir, "t/like a header.md", like_a_header);
    let commit = write(&place.dir, "t/last.md", "no line break at the end");
    let paths = [
        "t/empty.md",
        "t/nope.md",
        "t/like a header.md",
        "t/last.md",
        "t/empty.md",
    ];
    let read = crate::git::blobs(&place.dir, &commit, &paths).await;
    let expected = vec![
        Some(Vec::new()),
        None,
        Some(like_a_header.as_bytes().to_vec()),
        Some(b"no line break at the end".to_vec()),
        Some(Vec::new()),
    ];
    assert_eq!(read, Ok(expected));
    let refused = crate::git::blobs(&place.dir, &commit, &["t/a\nb.md"]).await;
    assert!(refused.is_err(), "{refused:?}");
}

/// Each file of the directory, by its path from `root`, with its text.
fn files_under(root: &Path, dir: &Path, into: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(root.join(dir)).expect("the directory is read") {
        let entry = entry.expect("the directory is read");
        let path = dir.join(entry.file_name());
        if entry.file_type().expect("the file is looked at").is_dir() {
            files_under(root, &path, into);
        } else {
            let text = std::fs::read_to_string(root.join(&path)).expect("the file is read");
            into.push((path.to_string_lossy().into_owned(), text));
        }
    }
}

// The tree's format (`[format]` of `flow/agents/tree.toml`, with its words in `flow/agents/message/given.toml`) finds
// every entry of this repository's own design tree as the tree's rules (`flow/agents/tree_rules.md`) write one, and
// gives each whole. By those rules the principles are in `principles/` and the decisions in `decisions/`, an entry
// begins `### principle <name>` or `### decision <name>`, "each line of an entry" is "one line of the file" and one
// blank line is between entries: so an entry is its heading and the lines after it up to a blank line or the file's
// end. Each is given under its file, the principles' files before the decisions', in the order of their paths
// (acceptance 2), and none of the names is unknown. The rules' own templates, which `flow/agents/tree_rules.md` writes
// as headings in its code fences, are no entry: that file is not in the tree.
//
// Alone it takes 0.34 s in CI, copying the whole tree (55 files, 313 KB when it was written) into a repository of its
// own, and grows with the tree. It is the only test of the real format against the real tree, which the tests of
// the format each write by hand: a heading form, a directory or the words of `given.toml` that no longer match the
// tree would pass them all. It cannot take a sample of the tree, since an entry the format misses could be in any file,
// and it is no part of another test, whose small trees are what make their faults readable.
#[tokio::test]
async fn this_repository_s_tree_format_finds_and_gives_whole_every_entry_of_its_own_design_tree() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let agents = repo_flows::beside();
    let text = std::fs::read_to_string(root.join(flow::agents::DECLARATION)).expect("the declaration is read");
    let declaration = flow::agents::Declaration::read(&text, flow::agents::DECLARATION, &agents)
        .expect("the repository's declaration is one");
    let format = agents.acts.tree.format.clone();
    let tree = declaration.tree.clone();
    let words = agents.given.entries.clone();
    let design = tree.trim_end_matches('/');
    let readme = std::fs::read_to_string(root.join("flow/agents/tree_rules.md")).expect("the tree's rules are read");
    for template in ["### principle <a-short-name>", "### decision <a-short-name>"] {
        assert!(
            readme.lines().any(|line| line == template),
            "the rules write {template}"
        );
    }
    let (_repo, place) = started().await;
    let mut parts = Vec::new();
    let mut references = Vec::new();
    for (dir, kind) in [("principles", "principle"), ("decisions", "decision")] {
        let mut files = Vec::new();
        files_under(&root, &Path::new(design).join(dir), &mut files);
        files.sort();
        let before = references.len();
        for (path, text) in &files {
            let at = place.dir.join(path);
            std::fs::create_dir_all(at.parent().expect("a directory")).expect("the directory is made");
            std::fs::write(&at, text).expect("the file is written");
            let lines: Vec<&str> = text.lines().collect();
            let mut of_file = Vec::new();
            for (i, line) in lines.iter().enumerate() {
                if let Some(name) = line.strip_prefix(&format!("### {kind} ")) {
                    let whole: Vec<&str> = lines[i..]
                        .iter()
                        .take_while(|l| !l.trim().is_empty())
                        .copied()
                        .collect();
                    of_file.push(whole.join("\n"));
                    references.push(format!("{kind} {name}"));
                }
            }
            if !of_file.is_empty() {
                parts.push(flow::agents::fill(&words.file, &[("path", path.as_str())]));
                parts.extend(of_file);
            }
        }
        assert!(references.len() > before, "the tree holds entries of the kind {kind}");
    }
    run(&place.dir, &["add", design]);
    run(&place.dir, &["commit", "-q", "-m", "Write the design tree"]);
    let commit = run(&place.dir, &["rev-parse", "HEAD"]);
    let names = references.join("\n");
    let unknown_of = |names: String| {
        let (dir, tree, format, commit) = (place.dir.clone(), tree.clone(), format.clone(), commit.clone());
        async move { unknown(&dir, &tree, &format, &commit, &names).await }
    };
    assert_eq!(unknown_of(names.clone()).await, Ok(Vec::new()));
    let templates = ["principle <a-short-name>", "decision <a-short-name>"].map(str::to_string);
    assert_eq!(unknown_of(templates.join("\n")).await, Ok(templates.to_vec()));
    let given = entries(&place.dir, &tree, &format, Some(&commit), &names, &words).await;
    assert_eq!(given, Ok(parts.join("\n\n")));
}

/// Writes the bytes to the file, commits it, and gives the commit.
fn write_bytes(dir: &Path, file: &str, bytes: &[u8]) -> String {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("a directory")).expect("the directory is made");
    std::fs::write(&path, bytes).expect("the file is written");
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", &format!("Write {file}")]);
    run(dir, &["rev-parse", "HEAD"])
}

const OPENING_FAULT: &str = "a file opens with `# <title>`, a blank line and one line of what it covers";

// A file of the tree that is not text is told at its first line, and one that holds nothing is told, as the script the
// check replaced told it, as not opening as a file should. Well under a second alone, on a repository of three commits;
// no other test takes a file's bytes from git to the check.
#[tokio::test]
async fn a_file_of_the_tree_that_is_not_text_or_holds_nothing_is_a_fault_at_its_first_line() {
    let (_repo, place) = started().await;
    write_bytes(&place.dir, "design/decisions/binary.md", &[0xff, 0xfe, b'A', b'\n']);
    write(&place.dir, "design/decisions/empty.md", "");
    let commit = write(
        &place.dir,
        "design/decisions/fine.md",
        "# Fine\n\nWhat it covers.\n\n### decision keep-it\nIt holds.\n- rejected: an agent proposed one; the owner \
         rejected it, because none.\n",
    );
    let told = formed(&place.dir, "design/", &rules(), &commit).await.expect("read");
    assert_eq!(
        told,
        [
            "design/decisions/binary.md:1: the file is not text, so its forms cannot be read".to_string(),
            format!("design/decisions/empty.md:1: {OPENING_FAULT}"),
        ]
    );
}

// A file of the tree that is not text is not a file with no entries: the look at the entries says which file it cannot
// read, where it would otherwise give the name as one the tree lacks. Well under a second alone, on a repository of three
// commits; no other test takes the bytes of a file to the look at the entries.
#[tokio::test]
async fn a_file_of_the_tree_that_is_not_text_is_named_by_the_look_at_the_entries_and_not_left_out() {
    let (_repo, place) = started().await;
    write_bytes(&place.dir, "design/decisions/binary.md", &[0xff, 0xfe, b'A', b'\n']);
    let commit = write(
        &place.dir,
        "design/decisions/fine.md",
        "# Fine\n\nWhat it covers.\n\n### decision keep-it\nIt holds.\n- rejected: an agent proposed one; the owner \
         rejected it, because none.\n",
    );
    let given = entries(
        &place.dir,
        "design/",
        &kinds_of_this_repository(),
        Some(commit.as_str()),
        "decision keep-it",
        &words(),
    )
    .await;
    let why = given.expect_err("the file is not text");
    assert!(
        why.contains("design/decisions/binary.md") && why.contains("not text"),
        "{why}"
    );
}

// A file whose name holds a space, a quotation mark or a letter outside ASCII is read and named as it is, not as git
// writes such a name where it quotes it, and the faults come in the order of the names, part by part. Well under
// a second alone, on a repository of four commits; it catches a listing of the files that quotes a name or splits it
// at a space, which no other test names.
#[tokio::test]
async fn files_whose_names_hold_a_space_a_quotation_mark_or_a_letter_outside_ascii_are_read_and_named_as_they_are() {
    let (_repo, place) = started().await;
    write(&place.dir, "design/decisions/a b.md", "bad\n");
    write(&place.dir, "design/decisions/q\"q.md", "bad\n");
    let commit = write(&place.dir, "design/decisions/\u{e9}.md", "bad\n");
    let told = formed(&place.dir, "design/", &rules(), &commit).await.expect("read");
    assert_eq!(
        told,
        [
            format!("design/decisions/a b.md:1: {OPENING_FAULT}"),
            format!("design/decisions/q\"q.md:1: {OPENING_FAULT}"),
            format!("design/decisions/\u{e9}.md:1: {OPENING_FAULT}"),
        ]
    );
}

// The tree may be in another directory of the project, named with or without a slash at its end: its files are named
// from the root of the repository, and the files of the same kinds of another directory are not read. Well under a
// second alone, on a repository of three commits; it catches a directory taken as `design/` whatever the declaration
// says.
#[tokio::test]
async fn a_tree_in_another_directory_is_read_there_and_named_from_the_repository_root_with_or_without_a_slash() {
    let (_repo, place) = started().await;
    write(&place.dir, "design/decisions/elsewhere.md", "bad\n");
    write(&place.dir, "docs/notes/principles/p.md", "bad\n");
    let commit = write(&place.dir, "docs/notes/decisions/d.md", "bad\n");
    let expected = [
        format!("docs/notes/principles/p.md:1: {OPENING_FAULT}"),
        format!("docs/notes/decisions/d.md:1: {OPENING_FAULT}"),
    ];
    for tree in ["docs/notes/", "docs/notes"] {
        let told = formed(&place.dir, tree, &rules(), &commit).await.expect("read");
        assert_eq!(told, expected, "{tree}");
    }
}

// The faults are told in the order the tree is read, a concept's file before the files of the concepts under it
// and before a file whose name only begins with its name and a hyphen, and the name two files hold is taken by the
// one read first, whichever of them git lists first: git lists `a-b.md` before `a/x.md`. The expectation is what the
// script this replaces printed for the same two files. Well under a second alone, on a repository of three commits;
// it catches the files read in git's order of paths.
#[tokio::test]
async fn files_are_read_in_the_order_of_their_parts_not_of_their_paths_so_that_the_first_to_hold_a_name_is_the_same() {
    let (_repo, place) = started().await;
    let text = "# T\n\nCovers.\n\n### decision same-name\nIt holds.\n- rejected: an agent proposed x; the owner rejected \
                it, because y.\n";
    write(&place.dir, "design/decisions/a-b.md", text);
    let commit = write(&place.dir, "design/decisions/a/x.md", text);
    let told = formed(&place.dir, "design/", &rules(), &commit).await.expect("read");
    assert_eq!(
        told,
        ["design/decisions/a-b.md:5: decision same-name: the name is taken by design/decisions/a/x.md:5"]
    );
}

// Data is held by the commit that is checked: a file removed since the commit is held by it and one removed in the
// commit is not, and a file in the worktree that no commit holds is not. Well under a second alone, on a repository of
// four commits; it catches data looked for on the disk of the worktree, which the script this replaces did.
#[tokio::test]
async fn data_is_held_by_the_commit_checked_and_not_by_the_worktree() {
    let (_repo, place) = started().await;
    let on_disk = |path: &str| place.dir.join(path).exists();
    write(&place.dir, "research/note.md", "Note.\n");
    let text = |path: &str| {
        format!(
            "# Extra\n\nWhat the tests add.\n\n### decision keep-it\nIt holds.\n- rejected: an agent proposed one; the \
             owner rejected it, because none (data: `{path}`).\n"
        )
    };
    let with_note = write(&place.dir, "design/decisions/extra.md", &text("research/note.md"));
    let without_note = remove(&place.dir, "research/note.md");
    assert!(!on_disk("research/note.md"));
    let fault = |path: &str| {
        format!("design/decisions/extra.md:7: decision keep-it: the data `{path}` is not in the repository")
    };
    let rules = rules();
    assert_eq!(
        formed(&place.dir, "design/", &rules, &with_note).await,
        Ok(Vec::new()),
        "the commit that held the file"
    );
    assert_eq!(
        formed(&place.dir, "design/", &rules, &without_note).await,
        Ok(vec![fault("research/note.md")]),
        "the commit that does not"
    );
    std::fs::create_dir_all(place.dir.join("research")).expect("the directory is made");
    std::fs::write(place.dir.join("research/untracked.md"), "Not committed.\n").expect("the file is written");
    let commit = write(&place.dir, "design/decisions/extra.md", &text("research/untracked.md"));
    assert!(on_disk("research/untracked.md"));
    assert_eq!(
        formed(&place.dir, "design/", &rules, &commit).await,
        Ok(vec![fault("research/untracked.md")]),
        "a file of the worktree no commit holds"
    );
}
