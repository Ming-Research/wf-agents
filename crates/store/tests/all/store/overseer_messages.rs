//! The messages between the overseer and each project's architect: a request is kept as its project's next message, by
//! the project's architect alone, and what the overseer has not answered is worked out of how far its words had read,
//! read from the store's file through a connection of its own.

use decide::{HaltId, RunId};
use store::{Fault, OverseerMessages, OverseerSide, OverseerStanding, PastLatest, Unanswered};
use work::Actor;

use super::*;

/// The architect of this project, with its root's work and the call of its round that asks.
fn architect(project: &str, work: u64, call: u64) -> Actor {
    Actor::Architect {
        project: project.to_string(),
        work,
        run: RunId(1),
        call: HaltId(call),
    }
}

/// The overseer's words to the project's architect at `at`, having read its messages up to `after`, said by the session
/// `overseer`, kept as the project's next message: the number they took.
fn overseer_says(store: &mut Store, project: &str, after: u64, at: u64) -> u64 {
    let by = Actor::Session("overseer".to_string());
    let kept = store.keep_overseer_words((project, &by), after, "Done.", Time(at));
    kept.expect("the store keeps the words")
        .expect("the words read no message past the latest")
}

// Requests are numbered within their project from one, in the order made, each kept with its maker and its words; a
// page gives a project's latest first, below a number where one is given, with how many the project has. Fails where
// the numbers run across projects, a request is lost or changed, or a page gives another project's.
#[test]
fn requests_are_numbered_within_their_project_and_read_by_page() {
    let db = Db::new();
    let mut store = db.open();
    let keep = |store: &mut Store, by: Actor, words: &str, at: u64| {
        (store.keep_overseer_request(&by, words, Time(at))).expect("the request is kept");
    };
    keep(&mut store, architect("alpha", 3, 7), "Install the linker.", 10);
    keep(&mut store, architect("beta", 5, 2), "Raise the limit.", 20);
    keep(&mut store, architect("alpha", 3, 9), "Start the engine again.", 30);
    let messages = OverseerMessages::open(&db.path).expect("the messages open");
    let page = messages.page("alpha", u64::MAX, 10).expect("the page is read");
    assert_eq!((page.count, page.read), (2, 0));
    let said: Vec<(u64, u64, &str, bool)> = (page.messages.iter())
        .map(|message| (message.n, message.at.0, message.text.as_str(), message.answered))
        .collect();
    assert_eq!(
        said,
        [
            (2, 30, "Start the engine again.", false),
            (1, 10, "Install the linker.", false)
        ]
    );
    assert_eq!(page.messages[1].by, architect("alpha", 3, 7));
    assert!(
        (page.messages.iter()).all(|message| message.side == OverseerSide::Architect && message.after.is_none()),
        "{page:?}"
    );
    let earlier = messages.page("alpha", 2, 10).expect("the page is read");
    assert_eq!(
        earlier.messages.iter().map(|message| message.n).collect::<Vec<_>>(),
        [1]
    );
    assert_eq!(messages.page("beta", u64::MAX, 10).expect("the page is read").count, 1);
    assert_eq!(messages.page("gamma", u64::MAX, 10).expect("the page is read").count, 0);
}

// Only a project's architect asks the overseer: a request said to be the owner's or a session's is refused, and nothing
// is kept. Fails where such a request is kept.
#[test]
fn a_request_of_anyone_but_a_projects_architect_is_refused_and_nothing_is_kept() {
    let db = Db::new();
    let mut store = db.open();
    for by in [Actor::Owner, Actor::Session("overseer".to_string())] {
        let refused = store.keep_overseer_request(&by, "Hello.", Time(1));
        assert!(
            matches!(
                refused,
                Err(Fault::Value {
                    table: "overseer_messages",
                    ..
                })
            ),
            "{refused:?}"
        );
    }
    let messages = OverseerMessages::open(&db.path).expect("the messages open");
    assert_eq!(messages.standing().expect("the standing is read"), Vec::new());
}

// What the overseer has not answered is each request past the furthest its words had read: a request made after it read
// stays unanswered though the overseer spoke after it, and a project each of whose requests it read has none. The work
// that asks is the newest unanswered request's. Fails where the overseer speaking last is taken to answer every
// request, a request it read is counted, or the asking work is an older request's.
#[test]
fn the_requests_past_what_the_overseer_read_stand_unanswered() {
    let db = Db::new();
    let mut store = db.open();
    let keep = |store: &mut Store, by: Actor, words: &str, at: u64| {
        (store.keep_overseer_request(&by, words, Time(at))).expect("the request is kept");
    };
    keep(&mut store, architect("alpha", 3, 1), "One.", 10);
    keep(&mut store, architect("alpha", 3, 2), "Two.", 20);
    keep(&mut store, architect("beta", 5, 1), "Three.", 30);
    assert_eq!(overseer_says(&mut store, "beta", 1, 35), 2);
    keep(&mut store, architect("alpha", 4, 3), "Four.", 40);
    assert_eq!(overseer_says(&mut store, "alpha", 1, 50), 4);
    let messages = OverseerMessages::open(&db.path).expect("the messages open");
    assert_eq!(
        messages.standing().expect("the standing is read"),
        [
            OverseerStanding {
                project: "alpha".to_string(),
                messages: 4,
                requests: Some(Unanswered {
                    count: 2,
                    first: Time(20),
                    last: Time(40),
                }),
                asking: Some(WorkNumber(4)),
            },
            OverseerStanding {
                project: "beta".to_string(),
                messages: 2,
                requests: None,
                asking: None,
            },
        ]
    );
    let page = messages.page("alpha", u64::MAX, 10).expect("the page is read");
    let answered: Vec<(u64, bool)> = (page.messages.iter())
        .map(|message| (message.n, message.answered))
        .collect();
    assert_eq!(answered, [(4, true), (3, false), (2, false), (1, true)]);
    assert_eq!(
        (page.messages[0].side, page.messages[0].after),
        (OverseerSide::Overseer, Some(1))
    );
}

// The table holds what a message is: the overseer's words say how far it read and a request does not, and a side is
// the architect or the overseer. Fails where a row against that is kept.
#[test]
fn the_table_keeps_no_message_against_its_side() {
    let db = Db::new();
    drop(db.open());
    let file = Connection::open(&db.path).expect("the file opens");
    let insert = |n: i64, who: &str, after: Option<i64>| {
        file.execute(
            "INSERT INTO overseer_messages (project, n, at, who, by, after, text) \
             VALUES ('alpha', ?1, 1, ?2, '\"Owner\"', ?3, 'x')",
            rusqlite::params![n, who, after],
        )
    };
    assert!(
        insert(1, "Overseer", None).is_err(),
        "the overseer's words read nothing"
    );
    assert!(
        insert(1, "Architect", Some(0)).is_err(),
        "a request says how far it read"
    );
    assert!(insert(1, "Owner", None).is_err(), "a side that is neither was kept");
    assert_eq!(insert(1, "Architect", None), Ok(1));
    assert_eq!(insert(2, "Overseer", Some(1)), Ok(1));
}

// The overseer's words cannot say they read past the project's latest message: such words are refused, saying how far
// they said and how far the messages go, and nothing is kept; at the latest they are kept, of a project with none at
// 0. Fails where words past the latest are kept, or words at it refused.
#[test]
fn the_overseers_words_past_the_latest_message_are_refused_and_nothing_is_kept() {
    let db = Db::new();
    let mut store = db.open();
    let by = Actor::Session("overseer".to_string());
    (store.keep_overseer_request(&architect("alpha", 3, 1), "One.", Time(10))).expect("the request is kept");
    let past = store.keep_overseer_words(("alpha", &by), 2, "Done.", Time(20));
    assert_eq!(past.expect("the store reads"), Err(PastLatest { after: 2, latest: 1 }));
    let none = store.keep_overseer_words(("beta", &by), 1, "Unasked.", Time(20));
    assert_eq!(none.expect("the store reads"), Err(PastLatest { after: 1, latest: 0 }));
    let messages = OverseerMessages::open(&db.path).expect("the messages open");
    assert_eq!(messages.page("alpha", u64::MAX, 10).expect("the page is read").count, 1);
    assert_eq!(messages.page("beta", u64::MAX, 10).expect("the page is read").count, 0);
    assert_eq!(
        overseer_says(&mut store, "beta", 0, 30),
        1,
        "words of no request are said at 0"
    );
    assert_eq!(overseer_says(&mut store, "alpha", 1, 40), 2);
}

#[test]
fn a_project_notice_keeps_its_active_and_withdrawn_states_across_reopening() {
    let db = Db::new();
    let publisher = architect("alpha", 3, 7);
    let active = store::ProjectNotice {
        revision: 1,
        text: Some("Batch checks.".into()),
    };
    db.open()
        .keep_project_notice(&publisher, "Conserve CI.", Time(10), &active)
        .unwrap();

    let mut reopened = db.open();
    assert_eq!(reopened.project_notice("alpha").unwrap(), Some(active));
    assert_eq!(reopened.project_notice("beta").unwrap(), None);
    let withdrawn = store::ProjectNotice {
        revision: 2,
        text: None,
    };
    reopened
        .keep_project_notice(&architect("alpha", 3, 8), "CI recovered.", Time(20), &withdrawn)
        .unwrap();
    drop(reopened);
    assert_eq!(db.open().project_notice("alpha").unwrap(), Some(withdrawn));
}
