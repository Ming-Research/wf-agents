//! What the loop does with the word of the watch of a project's main about its first-parent commits: it keeps the commits
//! the watch read, or why it could not, for the owner's pages; no work is written to or held for it.

use driver::main_line::{Line, MainCommit, NotByIdentity, Read};
use service::Message;

use crate::works::Trial;

fn commit(sha: &str) -> MainCommit {
    MainCommit {
        sha: sha.to_string(),
        time: 1_000,
        author: "Ada".to_string(),
        subject: "Fix it".to_string(),
        pulls: vec![4],
    }
}

#[test]
fn the_commits_the_watch_read_are_kept_and_a_failed_look_is_kept_since_its_first_and_a_read_ends_it() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    let before = trial.work(work).records.clone();
    assert!(trial.service.driver().main_lines().is_empty());
    let say = |trial: &mut Trial, read| {
        trial.take(Message::MainLine {
            project: "trial".to_string(),
            read,
        });
    };
    let read = Read {
        commits: vec![commit("a"), commit("b")],
        not_by: vec![NotByIdentity {
            sha: "c".to_string(),
            time: 1_000,
            author: "Ada <ada@example.org>".to_string(),
            committer: "GitHub <noreply@github.com>".to_string(),
            subject: "Fix it".to_string(),
        }],
    };
    say(&mut trial, Ok(Some(read.clone())));
    assert_eq!(
        trial.service.driver().main_lines().get("trial"),
        Some(&Line::Read(read))
    );
    for why in ["git failed", "GitHub answered 502"] {
        say(&mut trial, Err(why.to_string()));
    }
    let Some(Line::Unreadable { why, .. }) = trial.service.driver().main_lines().get("trial") else {
        panic!("a failed look is kept");
    };
    assert_eq!(why, "GitHub answered 502", "the latest reason");
    say(&mut trial, Ok(None));
    assert_eq!(trial.service.driver().main_lines().get("trial"), Some(&Line::Without));
    assert_eq!(trial.work(work).records, before, "no work is written to for it");
}
