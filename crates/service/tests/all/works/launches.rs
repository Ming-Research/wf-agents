//! How the launch the loop runs on ends, kept with how so that a launch is not read as one that ended without saying
//! how: by a signal the program was sent, and by the stop the owner asked for. A launch whose loop is not stopped has no
//! end.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;
use service::{Scripted, Service, TokioClock};
use store::EndHow;

use crate::works::{Forks, START, open, trial_script};

/// The loop on a store in a directory, with what the test needs to read the store's file beside it.
fn opened() -> (tempfile::TempDir, Service, service::Inbox) {
    let dir = tempfile::tempdir().expect("a directory for the store");
    let path = dir.path().join("store.sqlite");
    let (service, inbox) = open(
        &path,
        &trial_script(),
        &Arc::new(TokioClock::new(START)),
        &Arc::new(Mutex::new(BTreeSet::new())),
        (None, None, &Forks::default()),
        &Scripted::halts(),
        "claude",
    );
    (dir, service, inbox)
}

/// The launches the store holds with how each ended, in order: none where it has no end.
fn ends(dir: &tempfile::TempDir) -> Vec<(i64, Option<String>, Option<String>)> {
    let db = Connection::open(dir.path().join("store.sqlite")).expect("the database opens");
    let mut query = db
        .prepare("SELECT l.n, e.how, e.why FROM launches l LEFT JOIN launch_ends e ON e.launch = l.n ORDER BY l.n")
        .expect("the query is made");
    query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .expect("the rows are read")
        .collect::<Result<_, _>>()
        .expect("the rows are read")
}

// A signal the program was sent ends the loop at once, with the end kept as it was said and given as how the loop
// ended; the loop that is still going has no end kept. Fails where the loop ends without keeping how, says another end
// than the one it kept, or keeps an end for a loop that goes on.
#[tokio::test(start_paused = true)]
async fn a_signal_ends_the_loop_and_keeps_the_end_of_its_launch_as_a_signal() {
    let (dir, service, inbox) = opened();
    assert_eq!(ends(&dir), [(1, None, None)], "a launch that has not ended has no end");
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    handle.ending(EndHow::Signal, "the program was sent TERM".to_string());
    let how = ran
        .await
        .expect("the loop ends")
        .expect("the loop ends without a fault");
    assert_eq!(how, EndHow::Signal, "the loop says how it ended");
    assert_eq!(
        ends(&dir),
        [(
            1,
            Some("Signal".to_string()),
            Some("the program was sent TERM".to_string())
        )]
    );
}

// The stop the owner asked for ends the loop once nothing is under way, and the launch's end is kept and given as that
// stop, not as a signal. Fails where a stop ends the launch with no end, or as another kind.
#[tokio::test(start_paused = true)]
async fn the_stop_the_owner_asked_for_ends_the_loop_and_keeps_the_end_of_its_launch_as_stopped() {
    let (dir, service, inbox) = opened();
    let handle = service.handle();
    let ran = tokio::spawn(service.run(inbox));
    handle
        .stop(false, store::OnRestart::Held)
        .await
        .expect("the stop is taken");
    let how = ran
        .await
        .expect("the loop ends")
        .expect("the loop ends without a fault");
    assert_eq!(how, EndHow::Stopped, "the loop says how it ended");
    let ended = ends(&dir);
    assert_eq!(ended.len(), 1, "{ended:?}");
    assert_eq!(ended[0].1.as_deref(), Some("Stopped"), "{ended:?}");
    assert!(
        ended[0].2.as_deref().is_some_and(|why| why.contains("owner")),
        "{ended:?}"
    );
}

// A process that fails after the loop was opened and before it was run ends the launch as a fault by the loop it holds,
// as the loop does for its own fault. Fails where such a launch is left with no end, which reads as one that ended
// without saying how.
#[tokio::test(start_paused = true)]
async fn a_launch_the_process_fails_before_running_the_loop_ends_as_a_fault() {
    let (dir, mut service, _inbox) = opened();
    service.fail_launch("the talks of the items cannot be read".to_string());
    assert_eq!(
        ends(&dir),
        [(
            1,
            Some("Fault".to_string()),
            Some("the talks of the items cannot be read".to_string())
        )]
    );
}
