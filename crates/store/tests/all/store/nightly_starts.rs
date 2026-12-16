//! What the store keeps of the starts of the nightly workflows the engine asked GitHub for: each row in the order it was
//! kept, across an opening, through a connection of its own; and the answers the table allows. That a file of an older
//! version is brought to the table, as a new file has it, is held for every migration by
//! `a_file_before_each_of_the_migrations_is_brought_to_the_current_one_as_it_is_opened`.

use store::{NightlyStart, NightlyStarts, StartAnswer};

use super::*;

fn start(project: &str, workflow: &str, after_run: u64, at: u64, answer: StartAnswer) -> NightlyStart {
    NightlyStart {
        project: project.to_string(),
        workflow: workflow.to_string(),
        after_run,
        at: Time(START + at),
        answer,
        why: match answer {
            StartAnswer::Failed => Some("HTTP 422: Workflow does not have 'workflow_dispatch' trigger".to_string()),
            _ => None,
        },
    }
}

// Reference: the schema's own words (db/schema.sql, `nightly_starts`): a row is kept for each request asked and for each
// answer, in the order they were kept, of the project and workflow they name, with the run the start was due after, when
// it was kept and, for a request that did not succeed, why; each project's rows are its own. Fails where a row is lost or
// changed, where the order is not the order of keeping, where a row of one project is given for another, or where the
// reason of a failed start is lost.
#[test]
fn each_start_is_kept_as_it_was_asked_and_answered_in_the_order_it_was_kept_across_an_opening() {
    let db = Db::new();
    let store = db.open();
    let starts = NightlyStarts::open(&db.path).expect("the starts open");
    let kept = vec![
        start("wf", "nightly.yml", 0, 1000, StartAnswer::Asked),
        start("wf", "nightly.yml", 0, 1001, StartAnswer::Failed),
        start("other", "nightly.yml", 5, 1500, StartAnswer::Asked),
        start("wf", "nightly.yml", 0, 2000, StartAnswer::Asked),
        start("wf", "nightly.yml", 0, 2001, StartAnswer::Accepted),
        start("wf", "soak.yml", 17, 3000, StartAnswer::Asked),
    ];
    for row in &kept {
        starts.keep(row).expect("it is kept");
    }
    let of = |project: &str| -> Vec<NightlyStart> { kept.iter().filter(|s| s.project == project).cloned().collect() };
    assert_eq!(starts.of_project("wf").expect("they are read"), of("wf"));
    assert_eq!(starts.of_project("other").expect("they are read"), of("other"));
    assert_eq!(starts.of_project("none").expect("they are read"), Vec::new());
    drop(store);
    let again = NightlyStarts::open(&db.path).expect("the starts open again");
    assert_eq!(again.of_project("wf").expect("they are read"), of("wf"));
}

// Reference: the schema's CHECKs: a request that did not succeed holds its reason, and no other row holds one; an answer
// that is none of the three is refused. A row refused is not kept. Fails where a failed start is kept with no reason, an
// accepted one with a reason, or an answer outside the three is accepted.
#[test]
fn a_failed_start_is_kept_with_its_reason_and_no_other_is_and_the_table_knows_three_answers() {
    let db = Db::new();
    let _store = db.open();
    let starts = NightlyStarts::open(&db.path).expect("the starts open");
    let mut without = start("wf", "nightly.yml", 0, 1, StartAnswer::Failed);
    without.why = None;
    assert!(
        starts.keep(&without).is_err(),
        "a failed start with no reason is refused"
    );
    let mut with = start("wf", "nightly.yml", 0, 2, StartAnswer::Accepted);
    with.why = Some("a reason".to_string());
    assert!(
        starts.keep(&with).is_err(),
        "an accepted start with a reason is refused"
    );
    let file = Connection::open(&db.path).expect("the database opens");
    let other = file.execute(
        "INSERT INTO nightly_starts (project, workflow, after_run, at, answer, why) VALUES ('wf', 'nightly.yml', 0, 3, 'sent', NULL)",
        [],
    );
    assert!(other.is_err(), "an answer the table does not know is refused");
    assert_eq!(starts.of_project("wf").expect("they are read"), Vec::new());
}
