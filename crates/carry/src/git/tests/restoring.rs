//! An owed restore of a testing round's change that git holds as something other than other content. git's own diff of
//! the branch from the commit the round began on is the oracle: the restore is made once it is empty.

use decide::{RunId, Seq};
use service::{Message, RoundReply};
use store::{ItemNumber, WorkNumber};
use work::restores::{Outcome, Restore};
use work::{RestoreFile, Work};

use super::{Repo, commit, run};
use crate::commit_lines::Whose;
use crate::git;
use crate::restore;
use crate::restoring::Restoring;

// A round that only makes a file executable changes its mode and no content. Where the restore is still owed, as after
// a stop between keeping it and putting the file back, it is to be made: git reports the file changed until it is.
// Fails where the owed restore is taken for made by the content alone and the mode stays on the branch.
#[tokio::test]
async fn an_owed_restore_of_a_change_of_mode_alone_is_made_before_it_is_kept_as_made() {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
    let place = started.expect("the work starts").place;
    commit(&place.dir, "tool.sh", "true\n");
    let began = run(&place.dir, &["rev-parse", "HEAD"]);
    run(&place.dir, &["update-index", "--chmod=+x", "tool.sh"]);
    run(&place.dir, &["commit", "-q", "-m", "Make it executable"]);
    run(&place.dir, &["checkout", "-q", "HEAD", "--", "tool.sh"]);
    let agents = run(&place.dir, &["rev-parse", "HEAD"]);
    let refused = restore::content(&place.dir, "HEAD", "tool.sh").await.unwrap();
    let work = Work {
        restores: vec![Restore {
            at: Seq(3),
            run: RunId(7),
            round: 1,
            began: Some(began.clone()),
            agents: Some(agents),
            files: vec![RestoreFile {
                path: "tool.sh".to_string(),
                from: Some(began.clone()),
                refused,
            }],
        }]
        .into(),
        ..Work::default()
    };

    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WorkNumber(1), RunId(7), to).teller();
    let loop_side = async {
        let mut outcomes = Vec::new();
        while let Some(Message::HappenedAndKept { event, kept, .. }) = told.recv().await {
            if let engine::Event::RestoreCame { outcome, .. } = event {
                outcomes.push(outcome);
            }
            kept.send(true).expect("the carrier waits for the answer");
        }
        outcomes
    };
    let carrier = async {
        let teller = teller;
        let tests = vec![":(glob)tests/**".to_string()];
        let restoring = Restoring {
            project: &repo.project,
            place: &place,
            main: "main",
            tests: &tests,
            whose: Whose {
                item: ItemNumber(36),
                work: WorkNumber(1),
            },
            teller: &teller,
        };
        restoring.owed(&work).await
    };
    let (made, outcomes) = tokio::join!(carrier, loop_side);
    assert_eq!(made, Ok(()));
    assert_eq!(outcomes, [Outcome::Made]);
    assert_eq!(run(&place.dir, &["diff", "--summary", &began, "HEAD"]), "");
}

/// A round changed `a.txt` and `b.txt` and its restore is owed; a person then commits `by_hand`, and the engine settles
/// what is owed. Gives the files it says it took back, each of which the commit it gives is to hold as the round left it
/// (git's `show` is the oracle).
async fn named_after(by_hand: &[(&str, &str)]) -> Vec<String> {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WorkNumber(1)), "main", "main", ()).await;
    let place = started.expect("the work starts").place;
    commit(&place.dir, "a.txt", "a before\n");
    commit(&place.dir, "b.txt", "b before\n");
    let began = run(&place.dir, &["rev-parse", "HEAD"]);
    commit(&place.dir, "a.txt", "a of the round\n");
    commit(&place.dir, "b.txt", "b of the round\n");
    let agents = run(&place.dir, &["rev-parse", "HEAD"]);
    let mut files = Vec::new();
    for path in ["a.txt", "b.txt"] {
        files.push(RestoreFile {
            path: path.to_string(),
            from: Some(began.clone()),
            refused: restore::content(&place.dir, "HEAD", path).await.unwrap(),
        });
    }
    let work = Work {
        restores: vec![Restore {
            at: Seq(3),
            run: RunId(7),
            round: 1,
            began: Some(began),
            agents: Some(agents),
            files,
        }]
        .into(),
        ..Work::default()
    };
    for (path, text) in by_hand {
        commit(&place.dir, path, text);
    }

    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WorkNumber(1), RunId(7), to).teller();
    let loop_side = async {
        while let Some(Message::HappenedAndKept { kept, .. }) = told.recv().await {
            kept.send(true).expect("the carrier waits for the answer");
        }
    };
    let carrier = async {
        let teller = teller;
        let tests = vec![":(glob)tests/**".to_string()];
        let restoring = Restoring {
            project: &repo.project,
            place: &place,
            main: "main",
            tests: &tests,
            whose: Whose {
                item: ItemNumber(36),
                work: WorkNumber(1),
            },
            teller: &teller,
        };
        restoring.settle_owed(&work).await
    };
    let (settled, ()) = tokio::join!(carrier, loop_side);
    let settled = settled.expect("the restore is made");
    let made = settled[0].made.as_ref().expect("a file was taken back");
    for path in &made.files {
        let version = run(&place.dir, &["show", &format!("{}:{path}", made.agents)]);
        assert_eq!(version, format!("{} of the round", &path[..1]), "{path}");
    }
    made.files.clone()
}

// A person puts one of two files of an owed restore back by hand, and the engine puts back the other. The commit given
// for each file it says it took back is to hold the version the round made of it (git's `show` is the oracle). Fails
// where the restore is kept anew under the head as it stands after the person's commit, which holds the round's version
// of one file only.
#[tokio::test]
async fn the_commit_given_for_an_owed_restore_holds_the_rounds_version_of_each_file_it_names() {
    assert_eq!(named_after(&[("a.txt", "a before\n")]).await, ["b.txt"]);
}

// A person puts one file of an owed restore back by hand and changes the other, so that nothing is left for the engine
// to put back: the commit given is to hold the round's version of the file it names all the same. Fails where the
// restore is kept anew under the head as it stands after the person's commits.
#[tokio::test]
async fn the_commit_given_where_a_person_left_nothing_to_put_back_holds_the_rounds_version() {
    let by_hand = [("a.txt", "a before\n"), ("b.txt", "b of a person\n")];
    assert_eq!(named_after(&by_hand).await, ["a.txt"]);
}
