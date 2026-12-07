//! What the loop does with what the engine says of a project's declaration, which it is told through its handle: each
//! reading is kept as a row of the store, and one of a declaration the engine cannot use, read after the start, is said
//! once in an observation of the engine's own project, however often the same text is read again.

use std::sync::Arc;
use std::time::Duration;

use service::{Message, Scripted, ToTheLoop};
use store::{DeclarationReading, Storage};

use crate::works::Trial;

/// The next thing the loop is sent, once it is: the clock being paused, a thing never sent fails the test at once.
async fn sent(trial: &mut Trial) -> Message {
    let waited = tokio::time::timeout(Duration::from_secs(3600), trial.inbox.recv()).await;
    waited
        .expect("the loop is sent something")
        .expect("the loop's channel stays open")
}

/// The reading of the project `trial`'s declaration at this commit, holding this text, unusable for this reason where
/// one is given.
fn reading(commit: &str, text: &str, unusable: Option<&str>, start: bool) -> DeclarationReading {
    DeclarationReading {
        project: "trial".to_string(),
        commit: commit.to_string(),
        text: Some(format!("# {text}\n")),
        unusable: unusable.map(str::to_string),
        start,
    }
}

// Each reading said through the handle reaches the loop and is kept, in the order it was said: the first of the launch
// whatever it is, a later one where its text or its being usable differs from the last; and the first reading of an
// unusable declaration after the start is said in an observation of the engine's own project, which names the project
// that was read, the commit and why, and a second reading of the same text at another commit says nothing more.
// Fails where the handle does not send a reading, the loop does not keep it, or it says the same declaration twice.
#[tokio::test(start_paused = true)]
async fn a_reading_said_through_the_handle_is_kept_and_an_unusable_one_is_said_once() {
    let mut trial = Trial::open();
    let handle = trial.service.handle();
    let why = "unknown key `nonsense`.";
    for said in [
        reading("aaaaaaa", "good", None, true),
        reading("bbbbbbb", "broken", Some(why), false),
        reading("ccccccc", "broken", Some(why), false),
        reading("ddddddd", "mended", None, false),
    ] {
        handle.declaration_read(said);
        let message = sent(&mut trial).await;
        assert!(matches!(message, Message::DeclarationRead { .. }));
        trial.take(message);
    }
    let reader = store::Store::open(&trial.path).expect("the store opens beside the loop's");
    let rows = reader.declaration_readings("trial").expect("the readings are read");
    let kept: Vec<(&str, Option<&str>)> = rows
        .iter()
        .map(|row| (row.commit.as_str(), row.unusable.as_deref()))
        .collect();
    assert_eq!(
        kept,
        [("aaaaaaa", None), ("bbbbbbb", Some(why)), ("ddddddd", None)],
        "the third is the second's text again, which is no news"
    );
    let said = reader.engine_observations().expect("the observations are read");
    assert_eq!(said.len(), 1, "{said:?}");
    assert_eq!(said[0].project.as_deref(), Some(Scripted::ENGINE_PROJECT));
    assert_eq!(said[0].reported_by.as_deref(), Some("trial"));
    assert!(
        said[0].text.contains("bbbbbbb") && said[0].text.contains(why),
        "{}",
        said[0].text
    );
    assert_eq!(rows[1].observation, Some(said[0].number), "the row names what said it");
}

// What whoever watches a project's main tells the loop, through the trait the watch is given, is sent as the message of
// each thing with what was told, in the order it was told: a reading, the nightly workflows, what main says, as the
// source the flows name, and a head that could not be read. Fails where one is sent as another or with another's words.
#[tokio::test(start_paused = true)]
async fn what_the_watch_of_a_project_tells_the_loop_is_sent_as_the_message_of_each_thing() {
    let mut trial = Trial::open();
    let to: Arc<dyn ToTheLoop> = Arc::new(trial.service.handle());
    to.declaration_read(reading("aaaaaaa", "good", None, true));
    to.nightly_declared("trial", vec!["nightly.yml".to_string()]);
    to.main_said("trial", "Main is at 1.");
    to.main_unreadable("trial", "GitHub answered 502");
    let first = sent(&mut trial).await;
    assert!(
        matches!(&first, Message::DeclarationRead { read } if read.project == "trial" && read.commit == "aaaaaaa"),
        "the reading"
    );
    let second = sent(&mut trial).await;
    assert!(
        matches!(&second, Message::NightlyDeclared { project, workflows }
            if project == "trial" && workflows.as_slice() == ["nightly.yml"]),
        "the workflows"
    );
    let third = sent(&mut trial).await;
    assert!(
        matches!(&third, Message::Outside { project, source, content }
            if project == "trial" && source == driver::MAIN && content == "Main is at 1."),
        "what main says"
    );
    let fourth = sent(&mut trial).await;
    assert!(
        matches!(&fourth, Message::MainUnreadable { project, why }
            if project == "trial" && why == "GitHub answered 502"),
        "the head that was not read"
    );
}
