//! How an answer about a change to a protected file holds once main moves on, and which reasons ask about it again.

use std::collections::BTreeMap;

use decide::{Answered, Questioned, Returned, RunId, Seq, Started};
use flow::agents::{AskProtected, fill};
use store::WorkNumber;
use work::{Back, Question, Work};

use super::{Repo, commit, run};
use crate::file_changes::{Change, Told, change};
use crate::git::{self, Place};
use crate::programs::Git;
use crate::protected::{Asked, Looked, Notes, asking, carry, held, look};

/// The option that takes a change back.
fn takes_back() -> u64 {
    if words().merges == 1 { 2 } else { 1 }
}

fn words() -> AskProtected {
    crate::acts::asks().protected
}

fn paths() -> Vec<String> {
    vec!["AGENTS.md".to_string(), "flow/".to_string()]
}

/// Writes the file in the directory, its own directory made where it has none, and commits it.
fn commits(dir: &std::path::Path, file: &str, text: &str) {
    if let Some(parent) = dir.join(file).parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    commit(dir, file, text);
}

/// A started work of a project whose main holds the file.
async fn started_on(file: &str, text: &str) -> (Repo, Place) {
    let repo = Repo::new("true");
    commits(&repo.project.repo, file, text);
    let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ())
        .await
        .expect("the work starts");
    (repo, started.place)
}

/// Twelve lines, `1` to `12`, with a line in the place of some of them.
fn lines_with(others: &[(usize, &str)]) -> String {
    (1..=12)
        .map(|n| match others.iter().find(|(at, _)| *at == n) {
            Some((_, text)) => format!("{text}\n"),
            None => format!("{n}\n"),
        })
        .collect()
}

fn because(path: &str, why: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(path.to_string(), why.to_string())])
}

/// What the engine finds as a round ends, of the cell the answer runs where `answers_here` says so.
async fn found(
    repo: &Repo,
    place: &Place,
    work: &Work,
    (given, answers_here): (&BTreeMap<String, String>, bool),
) -> Looked {
    let args = ["merge-base", "main", &place.reference()];
    let base = git::git(Git::Read, &repo.project.repo, &args).await.unwrap();
    let paths = paths();
    let of_paths = (paths.as_slice(), &[][..], None);
    let looked = look(
        place,
        Some(&base),
        of_paths,
        Asked::alone(&words()),
        work,
        (given, answers_here),
        None,
    )
    .await;
    looked.expect("the round's end looks")
}

/// The change as the check before the merge looks at it.
async fn checked(place: &Place, work: &Work) -> Change {
    let args = ["merge-base", "main", &place.reference()];
    let base = git::git(Git::Read, &place.dir, &args).await.unwrap();
    let mut change = change(place, &base, &place.reference(), &paths()).await.unwrap();
    carry(place, work, &words(), &mut change)
        .await
        .expect("the check compares");
    change
}

async fn holds(place: &Place, work: &Work) -> Vec<String> {
    let change = checked(place, work).await;
    let held = held(work, &words(), &change);
    held.into_iter().map(|file| file.path.clone()).collect()
}

/// A work whose runs' rounds each ended with the engine asking one of these questions, in turn, each answered with this
/// option where one is given before the next was asked.
fn asked_in_turn(questions: &[(&Question, Option<u64>)]) -> Work {
    let mut work = Work::default();
    for (run, (question, answer)) in (1..).map(RunId).zip(questions) {
        let at = |n: u64| Seq(run.0 * 4 + n);
        work.records.push_started(Started {
            run,
            cell: "build".into(),
            at: at(0),
            because: Vec::new(),
            basis: Default::default(),
        });
        work.records.push_returned(Returned {
            run,
            at: at(1),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        work.records.push_questions(Questioned {
            name: question.name().to_string(),
            cell: "build".into(),
            run,
            engine: true,
            waits: true,
            withdrawn: false,
            at: at(2),
        });
        if let Some(option) = *answer {
            work.records.push_answers(Answered {
                question: question.name().to_string(),
                version: at(2),
                option,
                why: None,
                at: at(3),
            });
        }
        let back = Back::Returned {
            dealt_with: Vec::new(),
            handed: Vec::new(),
            asks: Vec::new(),
            found: Vec::new(),
            said: Default::default(),
            engine: vec![(*question).clone()],
            waits_for: None,
            read: Vec::new(),
            seen: Vec::new(),
            expected: Default::default(),
            protected_reasons: Default::default(),
            branch_tree: None,
        };
        work.back.insert((run, 1), back.into());
    }
    work
}

/// The question a round asks of the file, with this reason.
async fn question(repo: &Repo, place: &Place, work: &Work, (path, why): (&str, &str)) -> Question {
    let looked = found(repo, place, work, (&because(path, why), false)).await;
    looked.asks.expect("the owner is asked")
}

/// What the question says of a file turned down before, asked then with this reason.
fn was_turned_down(why: &str) -> String {
    fill(&words().refused_before, &[("why", why)])
}

// Main changing a file elsewhere keeps a refusal as it keeps a yes: the file is not asked about again, the cell the
// answer runs is sent back for it, and the check says it was turned down. The same lines moved are another change,
// which needs a reason of its own.
#[tokio::test]
async fn main_changing_a_turned_down_file_elsewhere_keeps_the_refusal_until_its_lines_move() {
    let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
    commits(&place.dir, "flow/cell.toml", &lines_with(&[(3, "3\nlimit = 5")]));
    let asked = question(
        &repo,
        &place,
        &Work::default(),
        ("flow/cell.toml", "The flow needs it."),
    )
    .await;
    let turned_down = asked_in_turn(&[(&asked, Some(takes_back()))]);
    commits(&repo.project.repo, "flow/cell.toml", &lines_with(&[(12, "twelve")]));
    run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
    let kept = found(&repo, &place, &turned_down, (&BTreeMap::new(), true)).await;
    assert_eq!(
        (kept.asks, kept.unexplained, kept.refused),
        (None, vec![], vec!["flow/cell.toml".to_string()])
    );
    let change = checked(&place, &turned_down).await;
    let asked = asking(&turned_down, &words(), &change, &BTreeMap::new(), &Notes::new());
    assert!(
        matches!(&asked, Some(Question::Asked { ask, .. })
            if ask.contains(&was_turned_down("The flow needs it."))),
        "{asked:?}"
    );
    let moved = lines_with(&[(9, "9\nlimit = 5"), (12, "twelve")]);
    commits(&place.dir, "flow/cell.toml", &moved);
    let other = found(&repo, &place, &turned_down, (&BTreeMap::new(), true)).await;
    assert_eq!(
        (other.unexplained, other.refused),
        (vec!["flow/cell.toml".to_string()], vec![])
    );
}

// A reason is new only where no version turned down was asked with it, not the latest alone, and the space around it
// does not make it new. The question asked with a new one says the reason of the latest refusal.
#[tokio::test]
async fn a_reason_any_earlier_refusal_was_asked_with_is_not_new() {
    let (repo, place) = started_on("greeting.txt", "Hi.\n").await;
    commits(&place.dir, "AGENTS.md", "Rules.\n");
    let first = question(&repo, &place, &Work::default(), ("AGENTS.md", "The guide must say it.")).await;
    let once = asked_in_turn(&[(&first, Some(takes_back()))]);
    let second = question(&repo, &place, &once, ("AGENTS.md", "A check now reads the line.")).await;
    let twice = asked_in_turn(&[(&first, Some(takes_back())), (&second, Some(takes_back()))]);
    for old in [
        "The guide must say it.",
        "  The guide must say it.\n",
        "A check now reads the line.",
        " \n",
    ] {
        let looked = found(&repo, &place, &twice, (&because("AGENTS.md", old), true)).await;
        assert_eq!(
            (looked.asks, looked.refused),
            (None, vec!["AGENTS.md".to_string()]),
            "{old:?}"
        );
    }
    let third = because("AGENTS.md", "An agent missed it in a real round.");
    let anew = found(&repo, &place, &twice, (&third, true)).await.asks;
    assert!(
        matches!(&anew, Some(Question::Asked { ask, .. })
            if ask.contains(&was_turned_down("A check now reads the line."))),
        "{anew:?}"
    );
}

// A question that stands unanswered of another file is withdrawn once that file is taken back and only a file turned
// down remains, which the check still holds.
#[tokio::test]
async fn a_waiting_question_is_withdrawn_where_only_a_file_turned_down_remains() {
    let (repo, place) = started_on("greeting.txt", "Hi.\n").await;
    commits(&place.dir, "AGENTS.md", "Rules.\n");
    let first = question(&repo, &place, &Work::default(), ("AGENTS.md", "The guide must say it.")).await;
    commits(&place.dir, "flow/cell.toml", "title = \"A cell\"\n");
    let turned_down = asked_in_turn(&[(&first, Some(takes_back()))]);
    let second = question(&repo, &place, &turned_down, ("flow/cell.toml", "The flow needs it.")).await;
    let waiting = asked_in_turn(&[(&first, Some(takes_back())), (&second, None)]);
    run(&place.dir, &["rm", "-q", "flow/cell.toml"]);
    run(&place.dir, &["commit", "-q", "-m", "Take the cell back"]);
    let looked = found(&repo, &place, &waiting, (&BTreeMap::new(), false)).await;
    let withdrawn = Question::Withdrawn {
        name: words().name,
        why: words().withdrawn,
    };
    assert_eq!((looked.asks, looked.refused), (Some(withdrawn), vec![]));
    assert_eq!(holds(&place, &waiting).await, ["AGENTS.md"]);
}

// A telling whose content git does not hold cannot be placed on main's file: the file is held, and the look does not
// fail.
#[tokio::test]
async fn a_telling_git_holds_no_content_of_is_another_change_and_not_a_failed_look() {
    let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
    commits(&place.dir, "flow/cell.toml", &lines_with(&[(3, "3\nlimit = 5")]));
    let mut asked = question(
        &repo,
        &place,
        &Work::default(),
        ("flow/cell.toml", "The flow needs it."),
    )
    .await;
    let Question::Asked { about, .. } = &mut asked else {
        panic!("nothing is asked: {asked:?}");
    };
    let mut told: BTreeMap<String, Told> = serde_json::from_str(about.as_deref().unwrap()).unwrap();
    told.get_mut("flow/cell.toml").unwrap().to = "1".repeat(40);
    *about = Some(serde_json::to_string(&told).unwrap());
    let let_it = asked_in_turn(&[(&asked, Some(words().merges))]);
    commits(&repo.project.repo, "flow/cell.toml", &lines_with(&[(12, "twelve")]));
    run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
    assert_eq!(holds(&place, &let_it).await, ["flow/cell.toml"]);
}

// A change of a file's mode alone stays the one let merge while main changes the file's lines.
#[cfg(unix)]
#[tokio::test]
async fn a_mode_change_let_merge_stays_let_while_main_changes_the_files_lines() {
    let (repo, place) = started_on("flow/cell.toml", &lines_with(&[])).await;
    run(&place.dir, &["update-index", "--chmod=+x", "flow/cell.toml"]);
    run(&place.dir, &["commit", "-q", "-m", "Make the cell executable"]);
    run(&place.dir, &["checkout", "-q", "HEAD", "--", "flow/cell.toml"]);
    let asked = question(&repo, &place, &Work::default(), ("flow/cell.toml", "It runs.")).await;
    let let_it = asked_in_turn(&[(&asked, Some(words().merges))]);
    commits(&repo.project.repo, "flow/cell.toml", &lines_with(&[(12, "twelve")]));
    run(&place.dir, &["merge", "-q", "--no-edit", "main"]);
    assert_eq!(holds(&place, &let_it).await, Vec::<String>::new());
}
