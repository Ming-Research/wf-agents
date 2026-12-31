//! The lists of the files a work changes with why it changes them, of the project's expected values (the datum
//! `expected_files`) and of its protected paths (`protected_reasons`), which the reviews judge. A list is written where
//! the work's head is read ([`crate::branch`]) and where a round hands one in, from the reasons the records keep for the
//! change of each file as it is now, never from the text of a list. Where a changed file has no reason for its change,
//! no list of its kind is written, except that a protected file the owner let merge with none, or a temporary one the
//! work holds, which is never asked about, is listed as having none. A list is compared on each read of a work that has something to compare: a new head, a list written before, or a
//! reason kept.

use std::collections::BTreeMap;

use decide::BlockId;
use flow::{Compiled, agents::AskProtected, agents::fill};
use work::{Back, Explained, Reasoned, Work};

use crate::file_changes::{self, File, Told};
use crate::git::Place;
use crate::protected::{Approvals, Asked, never_merges};
use crate::sent_texts::Texts;
use crate::settings::Identity;

/// The paths whose changes the lists are of, and the words of the engine's question of a protected one, which tell
/// what the owner was asked and answered.
#[derive(Clone, Debug, Default)]
pub(crate) struct Paths {
    pub(crate) expected: Vec<String>,
    pub(crate) protected: Vec<String>,
    /// The patterns of the files under them that never merge (`[protected] temporary`).
    pub(crate) temporary: Vec<String>,
    /// The texts among them that agents are sent ([`crate::sent_texts`]).
    pub(crate) texts: Texts,
    pub(crate) ask: Option<AskProtected>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Expected,
    Protected,
}

#[derive(Clone, Debug)]
struct List {
    block: BlockId,
    kind: Kind,
    texts: flow::Texts,
    /// What its latest version says.
    last: Option<String>,
}

/// A reason the records keep for a change of a file.
#[derive(Clone, Debug)]
struct Entry {
    why: Option<String>,
    told: Told,
}

/// The lists of a flow as the records stand, with what they keep for them.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    lists: Vec<List>,
    paths: Paths,
    /// The entries of each file of the expected values, the latest first.
    expected: BTreeMap<String, Vec<Entry>>,
    /// The same of each protected file.
    protected: BTreeMap<String, Vec<Entry>>,
    approvals: Approvals,
}

/// The change an entry's `told` says, none where this engine cannot read it, so that it stands for nothing.
pub(crate) fn told(told: &str) -> Option<Told> {
    // default: a text that is no such record names no change, so no reason matches it.
    serde_json::from_str(told).ok()
}

/// Whether a reason kept with the change `told`, and `worktree` as the worktree held it, holds for the file's change as
/// it is.
pub(crate) fn holds(told: &str, worktree: Option<&str>, file: &File) -> bool {
    [Some(told), worktree]
        .into_iter()
        .flatten()
        .filter_map(self::told)
        .any(|kept| kept.is(&file.told))
}

/// The reason the latest return of the work that gave one for the file's change as it is gave of a protected file, and
/// whether the change it was kept with is that very change and not only the one the worktree held.
pub(crate) fn kept_protected(work: &Work, file: &File) -> Option<(String, bool)> {
    work.returns_latest_first().find_map(|back| {
        let Back::Returned { protected_reasons, .. } = back else {
            return None;
        };
        let kept = protected_reasons.get(&file.path)?;
        let why = kept.why.as_ref().filter(|why| !why.trim().is_empty())?;
        holds(&kept.told, kept.worktree.as_deref(), file).then(|| (why.clone(), holds(&kept.told, None, file)))
    })
}

impl Lists {
    /// The lists the flow has of the paths the project declares, with what the records of the work keep for them. Where
    /// it has none, the records are not read.
    pub(crate) fn of(flow: &Compiled, work: &Work, paths: Paths) -> Lists {
        let lists: Vec<List> = (flow.blocks.iter())
            .filter_map(|(block, declared)| {
                let kind = match declared.writers.outside.as_deref()? {
                    driver::EXPECTED_FILES if !paths.expected.is_empty() => Kind::Expected,
                    driver::PROTECTED_REASONS if !paths.protected.is_empty() && paths.ask.is_some() => Kind::Protected,
                    _ => return None,
                };
                // A list that cannot be read is compared with nothing, and so written anew.
                let last = decide::latest_version(&work.records, block, None)
                    // default: a list that cannot be read is compared with nothing, so it is written anew.
                    .and_then(|at| work.content(block, at).ok().flatten())
                    .map(|content| content.to_string());
                Some(List {
                    block: block.clone(),
                    kind,
                    texts: declared.writes.clone(),
                    last,
                })
            })
            .collect();
        if lists.is_empty() {
            return Lists::default();
        }
        let approvals = match &paths.ask {
            Some(ask) => Approvals::of(work, &Asked::of(ask, &paths.texts).all()),
            None => Approvals::default(),
        };
        let mut made = Lists {
            lists,
            paths,
            approvals,
            ..Lists::default()
        };
        for back in work.returns_latest_first() {
            if let Back::Returned {
                expected,
                protected_reasons,
                ..
            } = back
            {
                add_expected(&mut made.expected, expected);
                add_protected(&mut made.protected, protected_reasons);
            }
        }
        made
    }

    /// Takes in what a return that is not yet in the records keeps, as the latest.
    pub(crate) fn add(&mut self, expected: &BTreeMap<String, Explained>, protected: &BTreeMap<String, Reasoned>) {
        let mut latest = (BTreeMap::new(), BTreeMap::new());
        add_expected(&mut latest.0, expected);
        add_protected(&mut latest.1, protected);
        for (into, new) in [(&mut self.expected, latest.0), (&mut self.protected, latest.1)] {
            for (path, mut entries) in new {
                let kept = into.entry(path).or_default();
                entries.append(kept);
                *kept = entries;
            }
        }
    }

    /// Whether the list at this place may be written for a head that is not new: it has a version already, or a return
    /// kept something of its files. A work that passed its reviews before the list was has neither, and a first version
    /// written from what the owner was asked then would have the review run again on what did not change.
    fn starts(&self, n: usize) -> bool {
        let list = &self.lists[n];
        let entries = match list.kind {
            Kind::Expected => &self.expected,
            Kind::Protected => &self.protected,
        };
        list.last.is_some() || !entries.is_empty()
    }

    /// Whether there is anything for a list to be compared with, beside a head that is new.
    fn any_to_compare(&self) -> bool {
        self.lists.iter().any(|l| l.last.is_some()) || !self.expected.is_empty() || !self.protected.is_empty()
    }

    /// The new version of each list whose text differs from the latest, for the head of the work at this commit, which
    /// is `head_new` where no version of the head said it. Where nothing is there to compare, git is started for
    /// nothing. Where git cannot be read, no list is written.
    pub(crate) async fn read(
        &mut self,
        place: &Place,
        (main, identity): (&str, std::sync::Arc<Identity>),
        head: &str,
        head_new: bool,
    ) -> Result<Vec<(BlockId, String)>, String> {
        if self.lists.is_empty() || !(head_new || self.any_to_compare()) {
            return Ok(Vec::new());
        }
        let base = crate::head::held(&place.dir, main, head, &identity).await?;
        let mut new = Vec::new();
        for n in 0..self.lists.len() {
            if !(head_new || self.starts(n)) {
                continue;
            }
            let Some(text) = self.text(n, place, &base, head).await? else {
                continue;
            };
            let list = &mut self.lists[n];
            if list.last.as_deref() != Some(&text.0) && (list.last.is_some() || !text.1) {
                new.push((list.block.clone(), text.0.clone()));
                list.last = Some(text.0);
            }
        }
        Ok(new)
    }

    /// The text of the list at this place for the change from `base` to `head`, with whether it says that no file is
    /// changed; none where a changed file has no reason to be listed with.
    async fn text(&self, n: usize, place: &Place, base: &str, head: &str) -> Result<Option<(String, bool)>, String> {
        let list = &self.lists[n];
        let (paths, entries) = match list.kind {
            Kind::Expected => (&self.paths.expected, &self.expected),
            Kind::Protected => (&self.paths.protected, &self.protected),
        };
        let mut shown = Vec::new();
        let mut judged = false;
        for (blobs, path) in file_changes::raw(place, base, head, paths).await? {
            let none = Vec::new();
            // default: a file nothing gave a reason for has no entries.
            let entries = entries.get(&path).unwrap_or(&none);
            let (why, mut file) = matched(entries, place, (base, head), (&path, blobs)).await?;
            if list.kind == Kind::Protected {
                // What the owner was asked of the change holds while main changes the file elsewhere.
                self.approvals.carry(place, &mut file).await?;
            }
            let why = match (why, list.kind) {
                (Some(why), _) => why,
                (None, Kind::Expected) => return Ok(None),
                (None, Kind::Protected) => match self.approvals.why(&file) {
                    Some(why) => why,
                    // A file let merge with no reason, or one never asked about, is listed as having none.
                    None if self.approvals.lets_merge(&file) || never_merges(&self.paths.temporary, &file) => {
                        list.texts.must("no_reason").to_string()
                    }
                    None => return Ok(None),
                },
            };
            let grown = match list.kind {
                Kind::Expected => None,
                Kind::Protected => self.paths.texts.grown(&place.dir, &file).await?,
            };
            // A flow kept from before the ceilings has no words for a text agents are sent.
            let (words, grown) = match (grown, list.texts.get("text")) {
                (Some(grown), Some(words)) => (words, format!("{grown:+}")),
                _ => (list.texts.must("file"), String::new()),
            };
            judged |= !grown.is_empty();
            let places = [
                ("path", file.path.as_str()),
                ("why", why.as_str()),
                ("grown", grown.as_str()),
            ];
            shown.push(fill(words, &places));
        }
        shown.extend(judged.then(|| list.texts.get("judge")).flatten().map(str::to_string));
        Ok(Some(match shown.is_empty() {
            true => (list.texts.must("none").to_string(), true),
            false => (shown.join("\n\n"), false),
        }))
    }

    /// The blocks of the lists with what each latest version says, where it has one.
    pub(crate) fn latest(&self) -> impl Iterator<Item = (BlockId, String)> + '_ {
        (self.lists.iter()).filter_map(|l| Some((l.block.clone(), l.last.clone()?)))
    }
}

fn add_expected(into: &mut BTreeMap<String, Vec<Entry>>, from: &BTreeMap<String, Explained>) {
    for (path, explained) in from {
        if let Some(told) = told(&explained.told) {
            let why = Some(explained.why.clone());
            into.entry(path.clone()).or_default().push(Entry { why, told });
        }
    }
}

fn add_protected(into: &mut BTreeMap<String, Vec<Entry>>, from: &BTreeMap<String, Reasoned>) {
    for (path, reasoned) in from {
        if let Some(told) = told(&reasoned.told) {
            let why = reasoned.why.clone();
            into.entry(path.clone()).or_default().push(Entry { why, told });
        }
    }
}

/// The reason of the latest entry with one that is of the file's change as it is, and the file's change.
async fn matched(
    entries: &[Entry],
    place: &Place,
    (base, head): (&str, &str),
    (path, (from, to)): (&str, (String, String)),
) -> Result<(Option<String>, File), String> {
    // The diff is read for each file: the same blobs can differ in their mode, which only the diff tells.
    let file = file_changes::file(place, base, head, path, (&from, &to)).await?;
    let why = (entries.iter())
        .filter(|entry| entry.why.is_some() && entry.told.is(&file.told))
        .find_map(|entry| entry.why.clone());
    Ok((why, file))
}

#[cfg(test)]
pub(crate) mod tests {
    use decide::{Outsider, Seq, Written};
    use store::WorkNumber;

    use super::*;
    use crate::git::tests::{Repo, commit, run};
    use crate::git::{self, Place};

    const WORK: WorkNumber = WorkNumber(1);

    /// A flow of one cell that reads both lists, as this repository defines them.
    pub(crate) fn flow() -> Compiled {
        let flow = r#"
name = "tiny"
order = ["read"]

[limits]
runs = 10
returns = 10
calls = 10
leaves = 3
"#;
        let files = [
            ("lines/engineer.toml", ""),
            (
                "blocks/expected_files.toml",
                include_str!("../../../flow/data/expected_files.toml"),
            ),
            (
                "blocks/protected_reasons.toml",
                include_str!("../../../flow/data/protected_reasons.toml"),
            ),
            ("blocks/request.toml", "from = \"owner\"\n"),
        ];
        let cell = r#"
title = "Read"
kind = "agent"
line = "engineer"
task = "Read the reasons."
watches = ["request"]
reads = ["expected_files", "protected_reasons"]
outputs = []

[kinds]
request = "latest"
expected_files = "latest"
protected_reasons = "latest"
"#;
        let source = flow::Source {
            flow: flow.to_string(),
            cells: [("read".to_string(), cell.to_string())].into_iter().collect(),
            files: test_support::texts(&files),
        };
        let has = flow::Has {
            sources: [driver::EXPECTED_FILES, driver::PROTECTED_REASONS]
                .map(str::to_string)
                .into(),
            ..Default::default()
        };
        flow::compile(&source, &has).expect("the flow compiles")
    }

    /// Who a commit made to compare with is by.
    fn identity() -> std::sync::Arc<Identity> {
        std::sync::Arc::new(Identity {
            name: "Tests".to_string(),
            email: "tests@localhost".to_string(),
        })
    }

    pub(crate) fn paths() -> Paths {
        Paths {
            expected: vec!["data/".to_string()],
            protected: vec!["AGENTS.md".to_string()],
            temporary: Vec::new(),
            texts: Texts::default(),
            ask: Some(crate::acts::asks().protected),
        }
    }

    /// Writes the file under the directory, its own directory made where it has none, and commits it.
    fn commits(dir: &std::path::Path, file: &str, text: &str) -> String {
        if let Some(parent) = dir.join(file).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        commit(dir, file, text)
    }

    /// A started work of a project whose main holds an expected value and a protected file.
    async fn started() -> (Repo, Place) {
        let repo = Repo::new("true");
        commits(&repo.project.repo, "data/a.txt", "one\n");
        commits(&repo.project.repo, "AGENTS.md", "one\n");
        let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
            .await
            .unwrap();
        (repo, started.place)
    }

    /// The change of the file as the work has it at this head, as an entry keeps it.
    async fn told_at(place: &Place, head: &str, path: &str) -> String {
        let base = crate::head::held(&place.dir, "refs/heads/main", head, &identity())
            .await
            .unwrap();
        let change = file_changes::change(place, &base, head, &[path.to_string()])
            .await
            .unwrap();
        serde_json::to_string(&change.files[0].told).unwrap()
    }

    fn explained(why: &str, told: &str) -> BTreeMap<String, Explained> {
        let explained = Explained {
            why: why.to_string(),
            told: told.to_string(),
            worktree: None,
        };
        [("data/a.txt".to_string(), explained)].into()
    }

    fn reasoned(why: Option<&str>, told: &str) -> BTreeMap<String, Reasoned> {
        let reasoned = Reasoned {
            why: why.map(str::to_string),
            told: told.to_string(),
            worktree: None,
        };
        [("AGENTS.md".to_string(), reasoned)].into()
    }

    async fn read(lists: &mut Lists, place: &Place, head: &str, head_new: bool) -> Vec<(BlockId, String)> {
        lists
            .read(place, ("refs/heads/main", identity()), head, head_new)
            .await
            .unwrap()
    }

    fn text<'n>(new: &'n [(BlockId, String)], block: &str) -> &'n str {
        let found = new.iter().find(|(b, _)| *b == BlockId::from(block));
        &found.unwrap_or_else(|| panic!("no version of {block}: {new:?}")).1
    }

    // A telling a record kept with its word counts, from before they were dropped, still gives its reason to its change.
    #[tokio::test]
    async fn a_telling_kept_with_its_word_counts_still_gives_its_reason_to_its_change() {
        let (_repo, place) = started().await;
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let told = told_at(&place, &head, "data/a.txt").await;
        let kept = told.replacen('{', "{\"words\":[1,2],", 1);
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        lists.add(&explained("First.", &kept), &BTreeMap::new());
        let new = read(&mut lists, &place, &head, true).await;
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: First.");
    }

    // The same contents at both ends of a change are not the same change when the file's mode differs: the reason of
    // the change that makes the file executable does not stand for the change of its contents alone. Fails where the
    // list is told by the blobs of the two ends, which carry no mode.
    #[tokio::test]
    async fn a_change_of_the_same_contents_is_not_given_the_reason_of_a_change_of_their_mode() {
        use std::os::unix::fs::PermissionsExt;
        let (_repo, place) = started().await;
        let file = place.dir.join("data/a.txt");
        std::fs::write(&file, "two\n").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        run(&place.dir, &["add", "data/a.txt"]);
        run(&place.dir, &["commit", "-q", "-m", "Make the file executable"]);
        let moded = run(&place.dir, &["rev-parse", "HEAD"]);
        let told = told_at(&place, &moded, "data/a.txt").await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        lists.add(&explained("First.", &told), &BTreeMap::new());
        // Another head has the same contents, and the file's mode as main has it: the same blobs, another change.
        run(&place.dir, &["checkout", "-q", "--detach", "main"]);
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let new = read(&mut lists, &place, &head, true).await;
        assert_eq!(new, Vec::new(), "the change has no reason of its own: {new:?}");
    }

    // A temporary file is never asked about, so nothing but a return says why of it: the reason it gives at the round's
    // end is listed, and with none the list is written all the same and says so.
    #[tokio::test]
    async fn a_temporary_file_is_listed_with_the_reason_a_return_gave_or_as_having_none() {
        let (_repo, place) = started().await;
        let trial = ".github/workflows/tmp-trial.yml";
        commits(&place.dir, trial, "on: push\n");
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let paths = Paths {
            protected: vec![".github/workflows/".to_string()],
            temporary: vec![".github/workflows/tmp-*".to_string()],
            ..paths()
        };
        let words = paths.ask.clone().unwrap();
        for (why, listed) in [
            (Some("A trial."), "A trial."),
            (None, "No reason was given for this change."),
        ] {
            let given: BTreeMap<String, String> = why
                .into_iter()
                .map(|why| (trial.to_string(), why.to_string()))
                .collect();
            let base = crate::head::held(&place.dir, "refs/heads/main", &head, &identity())
                .await
                .unwrap();
            let of = (&paths.protected[..], &paths.temporary[..], None);
            let looked = crate::protected::look(
                &place,
                Some(&base),
                of,
                Asked::alone(&words),
                &Work::default(),
                (&given, true),
                None,
            )
            .await
            .unwrap();
            assert_eq!(looked.asks, None);
            let mut lists = Lists::of(&flow(), &Work::default(), paths.clone());
            lists.add(&BTreeMap::new(), &looked.reasons);
            let written = lists
                .read(&place, ("refs/heads/main", identity()), &head, true)
                .await
                .unwrap();
            let protected: Vec<&str> = (written.iter())
                .filter(|(_, text)| text.contains(trial))
                .map(|(_, text)| text.as_str())
                .collect();
            let [text] = protected[..] else {
                panic!("one list names the file: {written:?}");
            };
            assert!(text.starts_with(&format!("`{trial}`: ")), "{text}");
            assert!(text.ends_with(&format!(": {listed}")), "{text}");
        }
    }

    // The lists are written with the head that shows the change, a corrected reason at the same head writes a new
    // version and the same reason none, and a change no reason matches leaves the list as it was. Fails where a list
    // carries the reason of an older change, or a reading with nothing new writes a version.
    #[tokio::test]
    async fn a_list_follows_the_reason_that_matches_the_change_at_the_head() {
        let (_repo, place) = started().await;
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let told = told_at(&place, &head, "data/a.txt").await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        lists.add(&explained("First.", &told), &BTreeMap::new());
        let new = read(&mut lists, &place, &head, true).await;
        assert_eq!(
            new.len(),
            1,
            "no file of the protected paths is changed, and nothing was said of one: {new:?}"
        );
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: First.");
        assert_eq!(read(&mut lists, &place, &head, false).await, Vec::new());
        lists.add(&explained("First.", &told), &BTreeMap::new());
        assert_eq!(
            read(&mut lists, &place, &head, false).await,
            Vec::new(),
            "the same reason"
        );
        lists.add(&explained("Second.", &told), &BTreeMap::new());
        let new = read(&mut lists, &place, &head, false).await;
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: Second.");

        let again = commits(&place.dir, "data/a.txt", "three\n");
        assert_eq!(
            read(&mut lists, &place, &again, true).await,
            Vec::new(),
            "no reason for this change"
        );
        let told = told_at(&place, &again, "data/a.txt").await;
        lists.add(&explained("Third.", &told), &BTreeMap::new());
        let new = read(&mut lists, &place, &again, false).await;
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: Third.");

        run(&place.dir, &["checkout", "-q", "main", "--", "data/a.txt"]);
        run(&place.dir, &["commit", "-q", "-m", "Take the change back"]);
        let reverted = run(&place.dir, &["rev-parse", "HEAD"]);
        let new = read(&mut lists, &place, &reverted, true).await;
        assert_eq!(
            text(&new, "expected_files"),
            "The work changes no file of the project's expected values."
        );
        assert_eq!(read(&mut lists, &place, &reverted, false).await, Vec::new());
    }

    // The engine stops after it wrote the head and before it wrote the list: the read taken up again, of a head that is
    // not new, writes the list once, with the new head's reason and where the change only took a listed file back. A
    // protected file's reason given again writes nothing.
    async fn taken_up_again(file: &str, block: &str) {
        let (_repo, place) = started().await;
        let head = commits(&place.dir, file, "two\n");
        let told = told_at(&place, &head, file).await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        let give = |lists: &mut Lists, why: &str, told: &str| match block {
            "expected_files" => lists.add(&explained(why, told), &BTreeMap::new()),
            _ => lists.add(&BTreeMap::new(), &reasoned(Some(why), told)),
        };
        give(&mut lists, "First.", &told);
        read(&mut lists, &place, &head, true).await;
        give(&mut lists, "First.", &told);
        assert_eq!(
            read(&mut lists, &place, &head, false).await,
            Vec::new(),
            "the same reason"
        );

        let again = commits(&place.dir, file, "three\n");
        let told = told_at(&place, &again, file).await;
        give(&mut lists, "Second.", &told);
        let new = read(&mut lists, &place, &again, false).await;
        assert_eq!(text(&new, block), format!("`{file}`: Second."));
        assert_eq!(read(&mut lists, &place, &again, false).await, Vec::new());

        run(&place.dir, &["checkout", "-q", "main", "--", file]);
        run(&place.dir, &["commit", "-q", "-m", "Take the change back"]);
        let reverted = run(&place.dir, &["rev-parse", "HEAD"]);
        let new = read(&mut lists, &place, &reverted, false).await;
        assert!(text(&new, block).starts_with("The work changes no "), "{new:?}");
        assert_eq!(read(&mut lists, &place, &reverted, false).await, Vec::new());
    }

    #[tokio::test]
    async fn a_read_taken_up_again_writes_the_list_of_the_expected_values_the_head_was_written_without() {
        taken_up_again("data/a.txt", "expected_files").await;
    }

    #[tokio::test]
    async fn a_read_taken_up_again_writes_the_list_of_protected_files_the_head_was_written_without() {
        taken_up_again("AGENTS.md", "protected_reasons").await;
    }

    // A deleted file of the expected values is a change, listed with its reason.
    #[tokio::test]
    async fn a_deleted_file_is_listed_with_its_reason() {
        let (_repo, place) = started().await;
        run(&place.dir, &["rm", "-q", "data/a.txt"]);
        run(&place.dir, &["commit", "-q", "-m", "Delete the value"]);
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let told = told_at(&place, &head, "data/a.txt").await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        lists.add(&explained("Gone.", &told), &BTreeMap::new());
        let new = read(&mut lists, &place, &head, true).await;
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: Gone.");
    }

    // Git is started for a list only where there is something to compare: none where the project declares no paths, or
    // the head is not new and nothing is kept; the main the head holds and one raw diff for each kind that has a
    // version or an entry where the files are unchanged, and at a new head the other kind's too, with the diff of each
    // changed file besides.
    #[tokio::test]
    async fn the_lists_start_git_only_where_there_is_something_to_compare() {
        let (repo, place) = started().await;
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let told = told_at(&place, &head, "data/a.txt").await;

        let mut none = Lists::of(&flow(), &Work::default(), Paths::default());
        let (new, starts) = git::tests::starts::counted(&repo, read(&mut none, &place, &head, true)).await;
        assert_eq!(new, Vec::new());
        git::tests::starts::made(&starts, &[]);

        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        let (new, starts) = git::tests::starts::counted(&repo, read(&mut lists, &place, &head, false)).await;
        assert_eq!(new, Vec::new());
        git::tests::starts::made(&starts, &[]);

        lists.add(&explained("Why.", &told), &BTreeMap::new());
        read(&mut lists, &place, &head, true).await;
        let (_, starts) = git::tests::starts::counted(&repo, read(&mut lists, &place, &head, false)).await;
        git::tests::starts::made(&starts, &[("git read", 3)]);

        let again = commits(&place.dir, "data/a.txt", "three\n");
        let (_, starts) = git::tests::starts::counted(&repo, read(&mut lists, &place, &again, true)).await;
        git::tests::starts::made(&starts, &[("git read", 4)]);
    }

    // Main moving under the work changes neither a reason's change nor the list. Fails where a merge of main loses the
    // reason or writes the list again.
    #[tokio::test]
    async fn a_merge_of_main_leaves_the_list_as_it_was() {
        let (repo, place) = started().await;
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let told = told_at(&place, &head, "data/a.txt").await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        lists.add(&explained("Why.", &told), &BTreeMap::new());
        read(&mut lists, &place, &head, true).await;
        commits(&repo.project.repo, "other.txt", "main's\n");
        run(&place.dir, &["merge", "--no-ff", "-q", "-m", "Take main in", "main"]);
        let merged = run(&place.dir, &["rev-parse", "HEAD"]);
        assert_eq!(read(&mut lists, &place, &merged, true).await, Vec::new());
    }

    // A protected file is listed with its reason, or as having none only once the owner let it merge; before that the
    // list is not written. Fails where an unapproved change is listed with no reason, or a given reason is left out.
    #[tokio::test]
    async fn a_protected_file_with_no_reason_holds_the_list_until_a_reason_is_given() {
        let (_repo, place) = started().await;
        let head = commits(&place.dir, "AGENTS.md", "two\n");
        let told = told_at(&place, &head, "AGENTS.md").await;
        let mut lists = Lists::of(&flow(), &Work::default(), paths());
        let new = read(&mut lists, &place, &head, true).await;
        assert!(
            new.iter().all(|(b, _)| *b != BlockId::from("protected_reasons")),
            "{new:?}"
        );
        lists.add(&BTreeMap::new(), &reasoned(Some("Needed."), &told));
        let new = read(&mut lists, &place, &head, false).await;
        assert_eq!(text(&new, "protected_reasons"), "`AGENTS.md`: Needed.");
    }

    // A list written before is the one compared with: the records' latest version of it, and the reasons their returns
    // keep. Fails where a restart writes the same list again, or misses the reason a later return corrected.
    #[tokio::test]
    async fn the_lists_of_a_work_are_read_again_from_its_records() {
        let (_repo, place) = started().await;
        let head = commits(&place.dir, "data/a.txt", "two\n");
        let told = told_at(&place, &head, "data/a.txt").await;
        let block = BlockId::from("expected_files");
        let mut work = Work::default();
        work.records.push_written(written());
        work.contents.insert((block, Seq(2)), "`data/a.txt`: First.".into());
        came_back(&mut work, decide::RunId(1), returned(explained("First.", &told)));
        let mut lists = Lists::of(&flow(), &work, paths());
        assert_eq!(read(&mut lists, &place, &head, false).await, Vec::new());
        came_back(&mut work, decide::RunId(2), returned(explained("Second.", &told)));
        let mut lists = Lists::of(&flow(), &work, paths());
        let new = read(&mut lists, &place, &head, false).await;
        assert_eq!(text(&new, "expected_files"), "`data/a.txt`: Second.");
    }

    /// Keeps the return as the next round of the run to come back, as the engine records it.
    pub(crate) fn came_back(work: &mut Work, run: decide::RunId, back: impl Into<std::sync::Arc<Back>>) {
        let at = work.tick();
        work.records.push_returned(decide::Returned {
            run,
            at,
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        let number = work.records.returns_of_run(run).len();
        work.back.insert((run, number), back.into());
    }

    fn written() -> Written {
        Written {
            at: Seq(2),
            block: BlockId::from("expected_files"),
            by: Outsider::Outside,
            matters: true,
            value: None,
            empty: false,
            said_to: None,
            exchange: None,
        }
    }

    fn returned(expected: BTreeMap<String, Explained>) -> Back {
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
            expected,
            protected_reasons: Default::default(),
            branch_tree: None,
        }
    }
}
