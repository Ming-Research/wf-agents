//! What the loop does with the word of the watch of a project's main that it could not read the head: it keeps it,
//! with since when and why, for the owner's pages, and a head said ends it; no work is written to or held for it. And
//! how it tells whoever listens that which projects' mains could not be read, or are red, changed.

use service::{Changed, Message};
use store::{NightlyRead, NightlyRun, NightlyState};
use tokio::sync::broadcast;
use work::Time;

use crate::works::Trial;

/// Whether a notice that has come says which projects' mains are red or could not be read changed, none left behind.
fn main_told(changes: &mut broadcast::Receiver<Changed>) -> bool {
    let told: Vec<Changed> = std::iter::from_fn(|| changes.try_recv().ok()).collect();
    told.iter().any(|changed| changed.main)
}

#[test]
fn a_head_the_watch_could_not_read_is_kept_since_its_first_look_and_a_head_said_ends_it() {
    let mut trial = Trial::open();
    let (_, work) = trial.add("Greet the user", &[]);
    let before = trial.work(work).records.clone();
    assert_eq!(trial.service.driver().unreadable_main(), vec![]);
    for why in ["GitHub could not be reached", "GitHub answered 502"] {
        trial.take(Message::MainUnreadable {
            project: "trial".to_string(),
            why: why.to_string(),
        });
    }
    let unread = trial.service.driver().unreadable_main();
    assert_eq!(unread.len(), 1, "{unread:?}");
    assert_eq!(
        (unread[0].project.as_str(), unread[0].why.as_str()),
        ("trial", "GitHub answered 502")
    );
    assert_eq!(trial.work(work).records, before, "no work is written to for it");
    trial.take(Message::Outside {
        project: "trial".to_string(),
        source: driver::MAIN.to_string(),
        content: "Main is at 1.".to_string(),
    });
    assert_eq!(trial.service.driver().unreadable_main(), vec![], "a head said ends it");
}

// The notice that something happened says where which projects' mains are red or could not be read changed, which the
// System view reads its span at once on: a head the watch could not read sets it; the same head unread again, since the
// same time, does not; a head said, which ends it, sets it again; a nightly workflow declared that has not run does
// not; and one that failed on main, which makes main red, sets it with the reading of the workflow. Fails where a main
// that cannot be read or turns red is told as no change of main, which leaves the System view's Now part a minute late.
#[test]
fn a_main_that_cannot_be_read_or_turns_red_is_told_as_a_change_of_main() {
    let mut trial = Trial::open();
    trial.add("Greet the user", &[]);
    let mut changes = trial.service.handle().changes();
    main_told(&mut changes);
    let unread = |why: &str| Message::MainUnreadable {
        project: "trial".to_string(),
        why: why.to_string(),
    };
    trial.take(unread("GitHub could not be reached"));
    assert!(main_told(&mut changes), "a head the watch could not read");
    trial.take(unread("GitHub answered 502"));
    assert!(!main_told(&mut changes), "the same head unread again");
    trial.take(Message::Outside {
        project: "trial".to_string(),
        source: driver::MAIN.to_string(),
        content: "Main is at 1.".to_string(),
    });
    assert!(main_told(&mut changes), "a head said");
    trial.take(Message::NightlyDeclared {
        project: "trial".to_string(),
        workflows: vec!["nightly.yml".to_string()],
    });
    assert!(!main_told(&mut changes), "a nightly workflow declared that has not run");
    assert!(trial.service.driver().red_main().is_empty());
    let failed = NightlyRead {
        project: "trial".to_string(),
        workflow: "nightly.yml".to_string(),
        read_at: Time(2_000),
        state: NightlyState::Failed,
        run: Some(NightlyRun {
            id: 7,
            url: "https://github.example/actions/runs/7".to_string(),
            commit: "1".to_string(),
            at: Time(1_000),
        }),
        why: None,
        held: false,
        found: None,
    };
    trial.take(Message::Nightly { read: failed });
    assert!(main_told(&mut changes), "a nightly workflow that failed on main");
    assert_eq!(trial.service.driver().red_main().len(), 1);
}
