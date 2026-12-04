//! What the loop does with the word of the watch of a project's main that it could not read the head: it keeps it,
//! with since when and why, for the owner's pages, and a head said ends it; no work is written to or held for it.

use service::Message;

use crate::works::Trial;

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
