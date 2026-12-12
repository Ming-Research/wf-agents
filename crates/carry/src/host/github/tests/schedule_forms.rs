//! The forms of a workflow file that the schedule reader takes, as YAML reads them: a byte order mark, the line endings,
//! a document marker, and a `schedule` key that is not one of the workflow's triggers.

use super::super::workflow::schedules;

const CRON: &str = "41 16 * * *";

// A file that begins with a byte order mark, as an editor on Windows may save it, has its schedule read. YAML 1.2.2
// (section 5.2) allows the mark at the start of a stream. Fails now: the mark stays on the `on` line, which is then no key,
// and the schedule that follows is reported as one the reader cannot take.
#[test]
fn a_file_that_begins_with_a_byte_order_mark_has_its_schedule_read() {
    let file = "\u{feff}on:\n  schedule:\n    - cron: '41 16 * * *'\njobs:\n  a:\n    runs-on: x\n";
    assert_eq!(schedules(file), Ok(vec![CRON.to_string()]));
}

// A file with Windows line endings has the schedule read as a file with Unix ones does: YAML 1.2.2 (section 5.4) reads a
// CR LF pair as one line break. Passes now; it guards the line split.
#[test]
fn a_file_with_windows_line_endings_has_its_schedule_read() {
    let file = "on:\r\n  schedule:\r\n    - cron: '41 16 * * *'\r\njobs:\r\n  a:\r\n    runs-on: x\r\n";
    assert_eq!(schedules(file), Ok(vec![CRON.to_string()]));
}

// A file that opens with the YAML document start marker has its schedule read: YAML 1.2.2 (section 9.1.2) allows `---`
// before the document. Passes now; it guards the marker line from being taken for a key.
#[test]
fn a_file_that_opens_with_a_document_marker_has_its_schedule_read() {
    let file = "---\non:\n  schedule:\n    - cron: '41 16 * * *'\njobs:\n  a:\n    runs-on: x\n";
    assert_eq!(schedules(file), Ok(vec![CRON.to_string()]));
}

// A `schedule` input of a manual run does not hide the schedule under `on:`. Passes now; it guards the depth handling
// against an input of the same name.
#[test]
fn a_schedule_input_of_a_manual_run_does_not_hide_the_real_schedule() {
    let file = "on:\n  workflow_dispatch:\n    inputs:\n      schedule:\n        description: when\n        required: false\n  \
                schedule:\n    - cron: '41 16 * * *'\njobs:\n  a:\n    runs-on: x\n";
    assert_eq!(schedules(file), Ok(vec![CRON.to_string()]));
}

// A `schedule` key that is an input of a step, not a trigger under `on:`, is not the workflow's schedule: a file with no
// trigger named `schedule` has none, and is read as a file with no schedule. YAML 1.2.2 gives the mapping key `with`'s
// `schedule` its own place, and the workflow's triggers are the keys under `on:`. Fails now: the reader takes any
// `schedule:` line as a schedule it cannot read.
#[test]
fn a_schedule_input_of_a_step_is_not_the_workflow_schedule() {
    let file = "on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n      - uses: example/report@v1\n        with:\n          \
                schedule: daily\n";
    assert_eq!(schedules(file), Ok(Vec::new()));
}

// The words `schedule:` in a run script are text, not a key, so they do not make the file's schedule one the reader
// cannot take. YAML 1.2.2 reads a plain scalar's text as text. Fails now, for the same reason as the step input above.
#[test]
fn a_run_script_that_names_a_schedule_is_no_schedule_the_reader_cannot_take() {
    let file = "on: push\njobs:\n  a:\n    runs-on: x\n    steps:\n      - run: echo \"schedule: none today\"\n";
    assert_eq!(schedules(file), Ok(Vec::new()));
}
