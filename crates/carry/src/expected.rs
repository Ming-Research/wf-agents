//! The data the project's tests expect (`[tests] expected` of its declaration), as a work's change touches it: the work
//! says why under each such file's path (`expected_changes` of a return of either kind) the new value is what the code should give,
//! and the test review is given each changed file with that reason (the datum `expected_files`, [`crate::reasons`]),
//! to judge it.
//!
//! The work's own change under those paths is told as [`crate::file_changes`] tells it. As a round of a line that may
//! change the work ends, a file of the change is explained where the return says why of it, or where any earlier return
//! of the work gave a reason for the file's change as it is now ([`Told::is`], committed or as the worktree then held
//! it), the latest such return's reason standing, so that a change taken back and made again has its earlier reason: a
//! file of neither is unexplained, and the return is sent back for it. The reasons are kept with the return that gave
//! them, each with the change it was given for ([`work::Explained`]); what is judged is read from those records alone,
//! never from the text of the datum, which is written for its reader and holds words an agent wrote.

use std::collections::BTreeMap;

use work::{Back, Explained, Work};

use crate::file_changes::{Change, File, change};
use crate::git::Place;

/// What the look finds of the work's change under the project's expected values as a round ends.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// Each changed file that is explained, with its reason and the change it holds for: kept with the return.
    pub(crate) explained: BTreeMap<String, Explained>,
    /// The path of each changed file that is not, which the return is sent back for.
    pub(crate) unexplained: Vec<String>,
}

/// The reason the latest return of the work that gave one for the file's change as it is gave: none where no return
/// gave one for that change.
fn standing(work: &Work, file: &File) -> Option<String> {
    work.returns_latest_first().find_map(|back| {
        let Back::Returned { expected, .. } = back else {
            return None;
        };
        let kept = expected.get(&file.path)?;
        // default: a reason kept in a form this cannot read stands for nothing.
        crate::reasons::holds(&kept.told, kept.worktree.as_deref(), file).then(|| kept.why.clone())
    })
}

/// The files of a change that something says why of, each with what is kept of it, and the paths of those that nothing
/// does.
type Explaining<'c> = (Vec<(&'c File, Explained)>, Vec<String>);

/// The explained files of a change and the paths of those that are not, as the return `given` says why of each file and
/// the work's earlier returns say it. Fails where the change of a file cannot be kept in the form the engine reads it
/// back in.
fn explaining<'c>(
    work: &Work,
    change: &'c Change,
    worktree: &'c [File],
    given: &BTreeMap<String, String>,
) -> Result<Explaining<'c>, String> {
    let (mut explained, mut unexplained) = (Vec::new(), Vec::new());
    let kept = |file: &File| {
        serde_json::to_string(&file.told).map_err(|e| format!("the change of {} could not be kept: {e}", file.path))
    };
    for file in &change.files {
        let said = given.get(&file.path).map(|why| why.trim());
        let said = said.filter(|why| !why.is_empty());
        // The worktree's content is the one a reason was given with, and no later round's that gave none.
        let given_now = said.is_some();
        match said.map(str::to_string).or_else(|| standing(work, file)) {
            Some(why) => {
                let other = worktree
                    .iter()
                    .find(|w| given_now && w.path == file.path && w.told != file.told);
                let told = kept(file)?;
                let worktree = other.map(kept).transpose()?;
                explained.push((file, Explained { why, told, worktree }));
            }
            None => unexplained.push(file.path.clone()),
        }
    }
    // A file only the worktree changes is sent back as uncommitted; a reason given for it is kept with that change.
    for file in worktree
        .iter()
        .filter(|w| change.files.iter().all(|f| f.path != w.path))
    {
        if let Some(why) = given
            .get(&file.path)
            .map(|why| why.trim())
            .filter(|why| !why.is_empty())
        {
            let explanation = Explained {
                why: why.to_string(),
                told: kept(file)?,
                worktree: None,
            };
            explained.push((file, explanation));
        }
    }
    Ok((explained, unexplained))
}

/// What the engine finds of the work's change under the project's expected values at the head of its branch as a round
/// ends, taken from `base`, where the work's branch left main, the return saying why of each file (`given`).
pub(crate) async fn look(
    place: &Place,
    base: &str,
    paths: &[String],
    work: &Work,
    given: &BTreeMap<String, String>,
    snapshot: Option<&str>,
) -> Result<Looked, String> {
    let changed = change(place, base, &place.reference(), paths).await?;
    let worktree = match snapshot {
        Some(tree) => change(place, base, tree, paths).await?.files,
        // default: a round that ends with nothing uncommitted under the paths has no other change to keep a reason with.
        None => Vec::new(),
    };
    let (explained, unexplained) = explaining(work, &changed, &worktree, given)?;
    Ok(Looked {
        explained: (explained.into_iter())
            .map(|(file, explained)| (file.path.clone(), explained))
            .collect(),
        unexplained,
    })
}

#[cfg(test)]
mod tests {
    use decide::RunId;
    use store::WorkNumber;

    use super::*;
    use crate::file_changes::Told;
    use crate::git;
    use crate::git::tests::{Repo, commit, run};
    use crate::programs::Git;

    const WORK: WorkNumber = WorkNumber(1);

    /// The paths the tests' project holds expected values in.
    fn paths() -> Vec<String> {
        vec!["data/".to_string()]
    }

    /// Why a return says the work changes each of these files, by its path.
    fn because(said: &[(&str, &str)]) -> BTreeMap<String, String> {
        (said.iter())
            .map(|(path, why)| (path.to_string(), why.to_string()))
            .collect()
    }

    /// A started work of a project whose main holds the files, its place.
    async fn started_on(files: &[(&str, &str)]) -> (Repo, Place) {
        let repo = Repo::new("true");
        for (file, text) in files {
            commits(&repo.project.repo, file, text);
        }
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

    /// What the look finds as a round ends with the work's branch as it is, the return saying this of why.
    async fn found(
        repo: &Repo,
        place: &Place,
        work: &Work,
        given: &BTreeMap<String, String>,
    ) -> Result<Looked, String> {
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await?;
        look(place, &base, &paths(), work, given, None).await
    }

    /// What the look finds where the return says nothing of why.
    async fn found_saying_nothing(repo: &Repo, place: &Place, work: &Work) -> Looked {
        let nothing = BTreeMap::new();
        found(repo, place, work, &nothing).await.unwrap()
    }

    /// The work as its records keep it after a round whose return was looked at, which kept what it explained.
    fn after(looked: &Looked) -> Work {
        let mut work = Work::default();
        crate::reasons::tests::came_back(
            &mut work,
            RunId(1),
            Back::Returned {
                dealt_with: Vec::new(),
                handed: Vec::new(),
                asks: Vec::new(),
                found: Vec::new(),
                said: Default::default(),
                engine: Vec::new(),
                waits_for: None,
                read: Vec::new(),
                seen: Vec::new(),
                expected: looked.explained.clone(),
                protected_reasons: Default::default(),
                branch_tree: None,
            },
        );
        work
    }

    // A reason given for a change not committed yet stands once that very content is committed, and for no other. Fails
    // where the reason is kept with no content, or stands for whatever the file holds later.
    #[tokio::test]
    async fn a_reason_given_for_an_expected_value_not_committed_holds_for_that_content_alone() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        std::fs::write(place.dir.join("data/a.txt"), "2\n").unwrap();
        let tree = git::snapshot(&place.dir, &place.reference(), &paths()).await.unwrap();
        let base = run(&repo.project.repo, &["rev-parse", "main"]);
        let said = because(&[("data/a.txt", "The sum grew.")]);
        let first = look(&place, &base, &paths(), &Work::default(), &said, tree.as_deref())
            .await
            .unwrap();
        let work = after(&first);
        commits(&place.dir, "data/a.txt", "3\n");
        let other = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(other.unexplained, ["data/a.txt"]);
        commits(&place.dir, "data/a.txt", "2\n");
        let same = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(same.unexplained, Vec::<String>::new());
    }

    // A file the work changes under the expected values, of which nothing says why, is unexplained: the return that does
    // the cell's work is sent back for it. Fails where a change of an expected file passes with no reason.
    #[tokio::test]
    async fn a_changed_file_of_the_expected_values_that_nothing_says_why_of_is_unexplained() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "data/a.txt", "2\n");
        let looked = found_saying_nothing(&repo, &place, &Work::default()).await;
        assert_eq!(looked.unexplained, vec!["data/a.txt".to_string()]);
        assert!(looked.explained.is_empty(), "{looked:?}");
        // A reason of blank words says nothing.
        let blank = because(&[("data/a.txt", "  \n")]);
        let looked = found(&repo, &place, &Work::default(), &blank).await.unwrap();
        assert_eq!(looked.unexplained, vec!["data/a.txt".to_string()]);
    }

    // A reason in the return explains the file and is kept with the change it was given for. Fails where the reason is
    // dropped.
    #[tokio::test]
    async fn a_reason_in_the_return_explains_the_file() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "data/a.txt", "2\n");
        let said = because(&[("data/a.txt", " The plan says 2. ")]);
        let looked = found(&repo, &place, &Work::default(), &said).await.unwrap();
        assert_eq!(looked.unexplained, Vec::<String>::new());
        let kept = &looked.explained["data/a.txt"];
        assert_eq!(kept.why, "The plan says 2.");
        assert!(serde_json::from_str::<Told>(&kept.told).is_ok(), "{kept:?}");
    }

    // A file of no change is no file of the values, and a file outside the paths asks nothing. Fails where either is
    // listed.
    #[tokio::test]
    async fn a_file_outside_the_paths_asks_nothing() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "other.txt", "x\n");
        let looked = found_saying_nothing(&repo, &place, &Work::default()).await;
        assert_eq!(looked, Looked::default());
    }

    // A file of the expected values that the work deletes is a change like any other: it is unexplained until a
    // reason is given. Fails where a deleted file is left out.
    #[tokio::test]
    async fn a_deleted_file_of_the_expected_values_is_a_change_that_asks_for_a_reason() {
        let (repo, place) = started_on(&[("data/a.txt", "one two\n")]).await;
        run(&place.dir, &["rm", "-q", "data/a.txt"]);
        run(&place.dir, &["commit", "-q", "-m", "Delete the file"]);
        let looked = found_saying_nothing(&repo, &place, &Work::default()).await;
        assert_eq!(looked.unexplained, vec!["data/a.txt".to_string()]);
        let said = because(&[("data/a.txt", "The plan drops it.")]);
        let looked = found(&repo, &place, &Work::default(), &said).await.unwrap();
        assert_eq!(looked.unexplained, Vec::<String>::new());
    }

    // A later return that says nothing of a file left as it was is not sent back: the reason a return before it gave
    // stands for the change it was given for. The work's records alone say it, with no datum among them. Fails where a
    // reason has to be given again, or is read from anything but the records.
    #[tokio::test]
    async fn a_reason_stands_while_the_files_change_is_the_same() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "data/a.txt", "2\n");
        let said = because(&[("data/a.txt", "The plan says 2.")]);
        let first = found(&repo, &place, &Work::default(), &said).await.unwrap();
        let work = after(&first);
        let later = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(later.unexplained, Vec::<String>::new());
        assert_eq!(later.explained, first.explained);
        // The change of the file is another one: the reason does not stand for it.
        commits(&place.dir, "data/a.txt", "3\n");
        let another = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(another.unexplained, vec!["data/a.txt".to_string()]);
    }

    // Main changing the same file elsewhere, taken into the work's branch, is no other change of the file: the reason
    // stands. Fails where the reason is asked for again.
    #[tokio::test]
    async fn a_reason_stands_where_main_changes_the_same_file_elsewhere() {
        let lines: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let (repo, place) = started_on(&[("data/a.txt", lines.as_str())]).await;
        commits(&place.dir, "data/a.txt", &lines.replace("line 1\n", "one\n"));
        let said = because(&[("data/a.txt", "The plan says one.")]);
        let first = found(&repo, &place, &Work::default(), &said).await.unwrap();
        let work = after(&first);
        let thirty = lines.replace("line 30\n", "thirty\n");
        commits(&repo.project.repo, "data/a.txt", &thirty);
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let later = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(later.unexplained, Vec::<String>::new(), "{later:?}");
        assert!(later.explained.contains_key("data/a.txt"), "{later:?}");
    }
}
