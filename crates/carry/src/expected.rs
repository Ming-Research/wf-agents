//! The data the project's tests expect (`[tests] expected` of its declaration), as a work's change touches it: the work
//! says why under each such file's path (`expected_changes` of a return) the new value is what the code should give,
//! and the test review is given each changed file with that reason (the datum `expected_files`), to judge it.
//!
//! The work's own change under those paths is told as [`crate::file_changes`] tells it. As a round of a line that may
//! change the work ends, a file of the change is explained where the return says why of it, or where the latest return
//! of the work that did gave a reason for the file's change as it is now ([`Told::is`]): a file of neither is
//! unexplained, and a return that does the cell's work is sent back for it. A return that asks for calls cannot say
//! why, and the round of its run that does the cell's work is held to it. The reasons are kept with the return that gave
//! them, each with the change it was given for ([`work::Explained`]); what is judged is read from those records alone,
//! never from the text of the datum, which is written for its reader and holds words an agent wrote.

use std::collections::BTreeMap;

use flow::{Texts, agents::fill};
use work::{Back, Explained, Work};

use crate::file_changes::{Change, File, Told, change};
use crate::git::Place;

/// What the look finds of the work's change under the project's expected values as a round ends.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Looked {
    /// Each changed file that is explained, with its reason and the change it holds for: kept with the return.
    pub(crate) explained: BTreeMap<String, Explained>,
    /// The path of each changed file that is not, which a return that does the cell's work is sent back for; none where
    /// the return only asks for calls.
    pub(crate) unexplained: Vec<String>,
    /// The change as the datum says it: each explained file with how many words its change adds and removes and its
    /// reason, in the words of the datum's definition.
    pub(crate) text: String,
}

/// The reason the latest return of the work that gave one for this file gave, where it gave it for the file's change as
/// it is: none where no return gave one, or the latest gave it for another change of the file, which holds no longer.
fn standing(work: &Work, file: &File) -> Option<String> {
    let latest = (work.back.values().rev()).find_map(|back| match &**back {
        Back::Returned { expected, .. } => expected.get(&file.path),
        _ => None,
    })?;
    // default: a reason kept in a form this cannot read stands for nothing, so the file is asked about again.
    let told: Told = serde_json::from_str(&latest.told).ok()?;
    told.is(&file.told).then(|| latest.why.clone())
}

/// The files of a change that something says why of, each with what is kept of it, and the paths of those that nothing
/// does.
type Explaining<'c> = (Vec<(&'c File, Explained)>, Vec<String>);

/// The explained files of a change and the paths of those that are not, as the return `given` says why of each file
/// where it does the cell's work, none where it only asks for calls, and the work's earlier returns say it. Fails where
/// the change of a file cannot be kept in the form the engine reads it back in.
fn explaining<'c>(
    work: &Work,
    change: &'c Change,
    given: Option<&BTreeMap<String, String>>,
) -> Result<Explaining<'c>, String> {
    let (mut explained, mut unexplained) = (Vec::new(), Vec::new());
    for file in &change.files {
        let said = given.and_then(|given| given.get(&file.path)).map(|why| why.trim());
        let said = said.filter(|why| !why.is_empty());
        match said.map(str::to_string).or_else(|| standing(work, file)) {
            Some(why) => {
                let told = serde_json::to_string(&file.told)
                    .map_err(|e| format!("the change of {} could not be kept: {e}", file.path))?;
                explained.push((file, Explained { why, told }));
            }
            None => unexplained.push(file.path.clone()),
        }
    }
    Ok((explained, unexplained))
}

/// The datum's text of these files, in the words of its definition: each file as its `file` says, a blank line between
/// two; its `none` where there is none.
fn said(texts: &Texts, files: &[(&File, Explained)]) -> String {
    if files.is_empty() {
        return texts.must("none").to_string();
    }
    let shown: Vec<String> = (files.iter())
        .map(|(file, explained)| {
            let (added, removed) = (file.added.to_string(), file.removed.to_string());
            let places = [
                ("path", file.path.as_str()),
                ("added", added.as_str()),
                ("removed", removed.as_str()),
                ("why", explained.why.as_str()),
            ];
            fill(texts.must("file"), &places)
        })
        .collect();
    shown.join("\n\n")
}

/// What the engine finds of the work's change under the project's expected values at the head of its branch as a round
/// ends, taken from `base`, where the work's branch left main, the return saying why of each file where it does the
/// cell's work (`given`), none where it only asks for calls. `texts` are the words of the datum's definition, none
/// where the flow has no such datum.
pub(crate) async fn look(
    place: &Place,
    base: &str,
    paths: &[String],
    work: &Work,
    given: Option<&BTreeMap<String, String>>,
    texts: Option<&Texts>,
) -> Result<Looked, String> {
    let changed = change(place, base, &place.reference(), paths).await?;
    let (explained, unexplained) = explaining(work, &changed, given)?;
    // default: a flow with no such datum has no words to say the files in and writes no version of it, so the text is
    // read only where the datum is (`look_at_the_expected`).
    let text = texts.map(|texts| said(texts, &explained)).unwrap_or_default();
    Ok(Looked {
        explained: (explained.into_iter())
            .map(|(file, explained)| (file.path.clone(), explained))
            .collect(),
        // default: no given reasons means the round only asks for calls, whose unexplained files are not held to it.
        unexplained: if given.is_some() { unexplained } else { Vec::new() },
        text,
    })
}

#[cfg(test)]
mod tests {
    use decide::RunId;
    use store::WorkNumber;

    use super::*;
    use crate::git;
    use crate::git::tests::{Repo, commit, run};
    use crate::programs::Git;

    const WORK: WorkNumber = WorkNumber(1);

    /// The paths the tests' project holds expected values in.
    fn paths() -> Vec<String> {
        vec!["data/".to_string()]
    }

    /// The words of the datum's definition, as the flow's file writes them.
    fn texts() -> Texts {
        let line = |name: &str, text: &str| (name.to_string(), text.to_string());
        Texts(vec![
            line("file", "`{path}` (+{added} -{removed} words): {why}"),
            line("none", "The work changes no file of the expected values."),
        ])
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

    /// What the look finds as a round ends with the work's branch as it is, the return saying this of why, none where it
    /// only asks for calls.
    async fn found(
        repo: &Repo,
        place: &Place,
        work: &Work,
        given: Option<&BTreeMap<String, String>>,
    ) -> Result<Looked, String> {
        let base = git::git(
            Git::Read,
            &repo.project.repo,
            &["merge-base", "main", &place.reference()],
        )
        .await?;
        look(place, &base, &paths(), work, given, Some(&texts())).await
    }

    /// What the look finds where the return says nothing of why.
    async fn found_saying_nothing(repo: &Repo, place: &Place, work: &Work) -> Looked {
        let nothing = BTreeMap::new();
        found(repo, place, work, Some(&nothing)).await.unwrap()
    }

    /// The work as its records keep it after a round whose return was looked at, which kept what it explained.
    fn after(looked: &Looked) -> Work {
        let mut work = Work::default();
        work.back.insert(
            (RunId(1), 1),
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
                protected: Default::default(),
                expected: looked.explained.clone(),
            }
            .into(),
        );
        work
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
        let looked = found(&repo, &place, &Work::default(), Some(&blank)).await.unwrap();
        assert_eq!(looked.unexplained, vec!["data/a.txt".to_string()]);
    }

    // A reason in the return explains the file and is kept with the change it was given for; the datum says the file with
    // the reason. Fails where the reason is dropped or the datum does not say it.
    #[tokio::test]
    async fn a_reason_in_the_return_explains_the_file_and_the_datum_says_it() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "data/a.txt", "2\n");
        let said = because(&[("data/a.txt", " The plan says 2. ")]);
        let looked = found(&repo, &place, &Work::default(), Some(&said)).await.unwrap();
        assert_eq!(looked.unexplained, Vec::<String>::new());
        let kept = &looked.explained["data/a.txt"];
        assert_eq!(kept.why, "The plan says 2.");
        assert!(serde_json::from_str::<Told>(&kept.told).is_ok(), "{kept:?}");
        assert_eq!(looked.text, "`data/a.txt` (+1 -1 words): The plan says 2.");
    }

    // A file of no change is no file of the datum, and says so; a file outside the paths asks nothing. Fails where either
    // is listed.
    #[tokio::test]
    async fn no_change_under_the_paths_says_so_and_a_file_outside_them_asks_nothing() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "other.txt", "x\n");
        let looked = found_saying_nothing(&repo, &place, &Work::default()).await;
        assert_eq!(
            looked,
            Looked {
                text: "The work changes no file of the expected values.".to_string(),
                ..Looked::default()
            }
        );
    }

    // A file of the expected values that the work deletes is a change like any other: it is unexplained until a
    // reason is given, and the datum says it with the words it removes. Fails where a deleted file is left out.
    #[tokio::test]
    async fn a_deleted_file_of_the_expected_values_is_a_change_that_asks_for_a_reason() {
        let (repo, place) = started_on(&[("data/a.txt", "one two\n")]).await;
        run(&place.dir, &["rm", "-q", "data/a.txt"]);
        run(&place.dir, &["commit", "-q", "-m", "Delete the file"]);
        let looked = found_saying_nothing(&repo, &place, &Work::default()).await;
        assert_eq!(looked.unexplained, vec!["data/a.txt".to_string()]);
        let said = because(&[("data/a.txt", "The plan drops it.")]);
        let looked = found(&repo, &place, &Work::default(), Some(&said)).await.unwrap();
        assert_eq!(looked.unexplained, Vec::<String>::new());
        assert_eq!(looked.text, "`data/a.txt` (+0 -2 words): The plan drops it.");
    }

    // A later return that says nothing of a file left as it was is not sent back: the reason a return before it gave
    // stands for the change it was given for. The work's records alone say it, with no datum among them. Fails where a
    // reason has to be given again, or is read from anything but the records.
    #[tokio::test]
    async fn a_reason_stands_while_the_files_change_is_the_same_and_asks_for_calls_hold_none_to_it() {
        let (repo, place) = started_on(&[("data/a.txt", "1\n")]).await;
        commits(&place.dir, "data/a.txt", "2\n");
        let said = because(&[("data/a.txt", "The plan says 2.")]);
        let first = found(&repo, &place, &Work::default(), Some(&said)).await.unwrap();
        let work = after(&first);
        let later = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(later.unexplained, Vec::<String>::new());
        assert_eq!(later.explained, first.explained);
        // The change of the file is another one: the reason does not stand for it.
        commits(&place.dir, "data/a.txt", "3\n");
        let another = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(another.unexplained, vec!["data/a.txt".to_string()]);
        // A return that only asks for calls cannot say why and is held to nothing.
        let asking = found(&repo, &place, &work, None).await.unwrap();
        assert_eq!(asking.unexplained, Vec::<String>::new());
    }

    // Main changing the same file elsewhere, taken into the work's branch, is no other change of the file: the reason
    // stands. Fails where the reason is asked for again.
    #[tokio::test]
    async fn a_reason_stands_where_main_changes_the_same_file_elsewhere() {
        let lines: String = (1..=30).map(|n| format!("line {n}\n")).collect();
        let (repo, place) = started_on(&[("data/a.txt", lines.as_str())]).await;
        commits(&place.dir, "data/a.txt", &lines.replace("line 1\n", "one\n"));
        let said = because(&[("data/a.txt", "The plan says one.")]);
        let first = found(&repo, &place, &Work::default(), Some(&said)).await.unwrap();
        let work = after(&first);
        let thirty = lines.replace("line 30\n", "thirty\n");
        commits(&repo.project.repo, "data/a.txt", &thirty);
        run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
        let later = found_saying_nothing(&repo, &place, &work).await;
        assert_eq!(later.unexplained, Vec::<String>::new(), "{later:?}");
        assert!(later.explained.contains_key("data/a.txt"), "{later:?}");
    }
}
