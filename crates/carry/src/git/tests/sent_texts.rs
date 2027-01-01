//! What a change of the texts agents are sent waits for, by their ceilings (`[protected.ceilings]`).

use std::collections::BTreeMap;

use decide::RunId;
use flow::agents::Protected;
use store::WorkNumber;
use work::{Back, Question, Work};

use super::{Repo, commit, run};
use crate::file_changes::Waits;
use crate::git::{self, Place};
use crate::protected::{Asked, Looked, held, look, parted, prepare};
use crate::sent_texts::{Texts, report};

const GUIDE: &str = "AGENTS.md";
const CELL: &str = "flow/cell.toml";
/// Ten characters of words, beside a comment, a name and a key that agents are not sent.
const CELL_TEXT: &str = "# Why.\nline = \"reader\"\ntask = \"Read it a.\"\n";

fn paths() -> Vec<String> {
    vec![GUIDE.to_string(), "flow/".to_string(), "wf-agents.toml".to_string()]
}

fn texts(ceilings: &[(&str, u64)]) -> Texts {
    let protected = Protected {
        paths: paths(),
        ceilings: ceilings.iter().map(|(path, most)| (path.to_string(), *most)).collect(),
        ..Protected::default()
    };
    Texts::of(&protected, &crate::acts::asks())
}

fn commits(dir: &std::path::Path, file: &str, text: &str) {
    if let Some(parent) = dir.join(file).parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    commit(dir, file, text);
}

/// A started work of a project whose main holds the guide, a cell and a declaration.
async fn started() -> (Repo, Place) {
    let repo = Repo::new("true");
    commits(&repo.project.repo, GUIDE, "Ten chars\n");
    commits(&repo.project.repo, CELL, CELL_TEXT);
    commits(
        &repo.project.repo,
        "wf-agents.toml",
        "[protected.ceilings]\n\"AGENTS.md\" = 10\n",
    );
    let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ())
        .await
        .expect("the work starts");
    (repo, started.place)
}

/// What the change at the head of the work's branch waits for, by its file, to merge into main as it is now.
async fn waits(repo: &Repo, place: &Place, texts: &Texts) -> BTreeMap<String, Waits> {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&place.dir, &["rev-parse", "HEAD"]);
    let base = run(&place.dir, &["merge-base", &main, &head]);
    let mut change = crate::file_changes::change(place, &base, &head, &paths())
        .await
        .unwrap();
    let words = crate::acts::asks().protected;
    let asked = Asked::of(&words, texts);
    prepare(place, &Work::default(), asked, (&main, &base, &head), &mut change)
        .await
        .unwrap();
    (change.files.into_iter()).map(|file| (file.path, file.waits)).collect()
}

async fn looked(repo: &Repo, place: &Place, texts: &Texts, work: &Work, why: &str) -> Looked {
    let base = run(&repo.project.repo, &["merge-base", "main", &place.reference()]);
    let given = BTreeMap::from([(GUIDE.to_string(), why.to_string())]);
    let words = crate::acts::asks().protected;
    let paths = paths();
    look(
        place,
        Some(&base),
        (&paths, &[], None),
        Asked::of(&words, texts),
        work,
        (&given, true),
        None,
    )
    .await
    .unwrap()
}

// A change of words that keeps to the ceiling waits for the review alone, one that goes over it for the owner, who is
// told the total and the ceiling. Fails where the ceiling is judged by the file's own growth, or is passed at it.
#[tokio::test]
async fn a_change_of_words_waits_for_the_review_up_to_the_ceiling_and_for_the_owner_over_it() {
    let (repo, place) = started().await;
    commits(&place.dir, GUIDE, "Ten chars, now 20..\n");
    assert_eq!(waits(&repo, &place, &texts(&[(GUIDE, 20)])).await[GUIDE], Waits::Review);
    let over = waits(&repo, &place, &texts(&[(GUIDE, 19)])).await;
    assert!(
        matches!(&over[GUIDE], Waits::Owner(why) if why.contains("20 characters") && why.contains("of 19")),
        "{over:?}"
    );
    assert_eq!(
        waits(&repo, &place, &texts(&[])).await[GUIDE],
        Waits::Answer,
        "a path with no ceiling is protected as before"
    );
}

// Of a flow's file only the words count, and only they may change on the review alone. Fails where a comment counts, or
// where a change of what the flow does passes as one of words.
#[tokio::test]
async fn of_a_flow_s_file_only_the_words_agents_are_sent_count() {
    let ceiling = texts(&[("flow/", 10)]);
    let (repo, place) = started().await;
    for (text, expected) in [
        (
            CELL_TEXT.replace("# Why.", "# A much longer comment than there was."),
            Waits::Review,
        ),
        (CELL_TEXT.replace("Read it a.", "Read it b."), Waits::Review),
        (CELL_TEXT.replace("\"reader\"", "\"writer\""), Waits::Answer),
        (format!("{CELL_TEXT}reads = [\"plan\"]\n"), Waits::Answer),
    ] {
        commits(&place.dir, CELL, &text);
        assert_eq!(waits(&repo, &place, &ceiling).await[CELL], expected, "{text}");
    }
    commits(&place.dir, CELL, &CELL_TEXT.replace("Read it a.", "Read it all."));
    let over = waits(&repo, &place, &ceiling).await;
    assert!(matches!(over[CELL], Waits::Owner(_)), "{over:?}");
}

// What main gained since the work left it counts with the work's change. Fails where only the work's branch is counted,
// by which two works that each keep to the ceiling go over it together.
#[tokio::test]
async fn what_main_gained_meanwhile_counts() {
    let ceiling = texts(&[("flow/", 25)]);
    let (repo, place) = started().await;
    commits(&place.dir, "flow/mine.md", "0123456789");
    assert_eq!(waits(&repo, &place, &ceiling).await["flow/mine.md"], Waits::Review);
    commits(&repo.project.repo, "flow/other.md", "0123456789");
    let over = waits(&repo, &place, &ceiling).await;
    assert!(
        matches!(&over["flow/mine.md"], Waits::Owner(why) if why.contains("30 characters")),
        "{over:?}"
    );
}

// The ceilings are the owner's: a change of one waits for the owner's own yes, and any other change of the declaration
// as before.
#[tokio::test]
async fn a_change_of_a_ceiling_waits_for_the_owner() {
    let (repo, place) = started().await;
    let file = "wf-agents.toml";
    commits(&place.dir, file, "[protected.ceilings]\n\"AGENTS.md\" = 11\n");
    let moved = waits(&repo, &place, &texts(&[(GUIDE, 10)])).await;
    assert!(matches!(moved[file], Waits::Owner(_)), "{moved:?}");
    commits(
        &place.dir,
        file,
        "tree = \"design/\"\n[protected.ceilings]\n\"AGENTS.md\" = 10\n",
    );
    assert_eq!(waits(&repo, &place, &texts(&[(GUIDE, 10)])).await[file], Waits::Answer);
}

// A round that keeps to the ceiling is still sent back until it says why, and asks nobody once it does; one that goes
// over asks the question the owner alone answers, whose yes lets it merge. Fails where a change with no reason passes,
// or the other question's answer lets it.
#[tokio::test]
async fn a_change_that_waits_for_the_review_is_explained_and_one_over_the_ceiling_is_the_owner_s() {
    let (repo, place) = started().await;
    commits(&place.dir, GUIDE, "Ten char.\n");
    let (under, over) = (texts(&[(GUIDE, 10)]), texts(&[(GUIDE, 9)]));
    let bare = looked(&repo, &place, &under, &Work::default(), "").await;
    assert_eq!((bare.asks, bare.unexplained), (None, vec![GUIDE.to_string()]));
    let said = looked(&repo, &place, &under, &Work::default(), "A round misread it.").await;
    assert_eq!((said.asks, said.asks_owner, said.unexplained), (None, None, Vec::new()));

    let asked = looked(&repo, &place, &over, &Work::default(), "A round misread it.").await;
    assert_eq!(asked.asks, None);
    let question = asked.asks_owner.expect("the owner is asked");
    assert!(
        matches!(&question, Question::Asked { name, ask, .. }
            if name == "agent_texts" && ask.contains("A round misread it.") && ask.contains("ceiling of 9")),
        "{question:?}"
    );
    let waits_still = async |work: &Work| {
        let base = run(&repo.project.repo, &["merge-base", "main", &place.reference()]);
        let head = place.reference();
        let mut change = crate::file_changes::change(&place, &base, &head, &paths())
            .await
            .unwrap();
        let words = crate::acts::asks().protected;
        let of = Asked::of(&words, &over);
        prepare(&place, work, of, (&base, &base, &head), &mut change)
            .await
            .unwrap();
        let parts = parted(work, of, change, &BTreeMap::new());
        assert!(parts.answered.files.is_empty(), "{parts:?}");
        !held(work, over.question().unwrap(), &parts.owners).is_empty()
    };
    let asked_with = |answer| crate::protected::tests::asked_with(question.clone(), answer);
    assert!(waits_still(&asked_with(None)).await);
    assert!(waits_still(&asked_with(Some(2))).await);
    assert!(!waits_still(&asked_with(Some(1))).await);
}

// The list the review judges names a text agents are sent with its growth, and ends with how it is judged; a list
// without one says nothing of it. Fails where another work is sent those words.
#[tokio::test]
async fn the_review_is_told_how_a_text_is_judged_only_where_one_changes() {
    for (ceilings, judged) in [(vec![(GUIDE, 10)], true), (Vec::new(), false)] {
        let (repo, place) = started().await;
        commits(&place.dir, GUIDE, "Eight c\n");
        let texts = texts(&ceilings);
        let said = looked(&repo, &place, &texts, &Work::default(), "A round misread it.").await;
        let mut work = Work::default();
        let back = Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: Vec::new(),
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: BTreeMap::new(),
            protected_reasons: Box::new(said.reasons),
            branch_tree: None,
        };
        crate::reasons::tests::came_back(&mut work, RunId(1), back);
        let paths = crate::reasons::Paths {
            texts,
            ..crate::reasons::tests::paths()
        };
        let mut lists = crate::reasons::Lists::of(&crate::reasons::tests::flow(), &work, paths);
        let head = run(&place.dir, &["rev-parse", "HEAD"]);
        let identity = std::sync::Arc::new(crate::settings::Identity {
            name: "Tests".to_string(),
            email: "tests@localhost".to_string(),
        });
        let new = lists
            .read(&place, ("refs/heads/main", identity), &head, true)
            .await
            .unwrap();
        let (_, list) = (new.iter())
            .find(|(block, _)| block.to_string() == "protected_reasons")
            .expect("the list is written");
        assert!(list.contains("A round misread it."), "{list}");
        assert_eq!(list.contains("(-2 characters"), judged, "{list}");
        assert_eq!(list.contains("\n\n"), judged, "{list}");
    }
}

// The report counts by the same rule as the check, and names what changed each path since.
#[tokio::test]
async fn the_report_says_each_ceiling_and_what_changed_under_it() {
    let (repo, _) = started().await;
    let dir = &repo.project.repo;
    let said = report(dir, "main", "1 day ago").await.unwrap();
    assert_eq!(said, ["AGENTS.md: 10 of 10 characters"], "nothing is older than a day");
    commits(dir, GUIDE, "Ten chars, now 20..\n");
    let said = report(dir, "main", "now").await.unwrap();
    assert_eq!(said, ["AGENTS.md: 20 of 10 characters, +0 since now"], "main as it is");
}
