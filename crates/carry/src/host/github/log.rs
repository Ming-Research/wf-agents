//! What a job's log on GitHub says of the step that failed the job, as a reader wants it. GitHub keeps a job's log as
//! plain text: each line after the time it was written, each step begun by a line `##[group]Run …` that names its
//! command or the action it uses, and a step that failed ended by a line `##[error]…`, such as `##[error]Process
//! completed with exit code 101.`; after the steps come the clean-up of the actions and of the runner. Only that form,
//! which is GitHub's own, is read here: what the project's tools print is given as they printed it.

use std::collections::BTreeMap;

use super::api::{Outcome, Step};
use super::gh::timestamp_second;

/// How GitHub begins the line that begins a step.
const STEP: &str = "##[group]Run ";

/// How GitHub begins the line of an error, such as the one that ends a step that failed.
const ERROR: &str = "##[error]";

/// What the step that failed the job printed, as its log holds it, whole: the line that names the step, then the lines
/// after the script and the environment GitHub lists for it, which its workflow holds, to the last error, which ended
/// it; a group that is not surely that list, such as one a tool printed, is kept. Each line is without the time before
/// it and without its control characters but tabs, so that neither the escapes that colour it nor what moves a terminal's cursor reaches the reader. With no error, the
/// lines run to the log's end; with no step begun before them, from its start. How much of it a round is given is
/// decided where it is given, as for what a test said.
pub(super) fn failed_step(log: &str) -> String {
    let lines: Vec<String> = log.lines().map(line).collect();
    let end = (lines.iter())
        .rposition(|l| l.starts_with(ERROR))
        // default: a log with no error line runs to its end and one with no step line from its start, as the doc says,
        // and the text is still shown.
        .map_or(lines.len(), |at| at + 1);
    // default: a log with no error line runs to its end and one with no step line from its start, as the doc says, and
    // the text is still shown.
    let begin = (lines[..end].iter()).rposition(|l| l.starts_with(STEP)).unwrap_or(0);
    let step = &lines[begin..end];
    let listed = step.first().and_then(|name| {
        let command = name.strip_prefix(STEP)?;
        let after = step.iter().position(|l| l == END)?;
        // An action's inputs may be known only as it runs, so only a script's list is left out: it begins with the
        // command itself and names its shell. A script may be called as an action of the repository is, `./name`.
        let list = &step[1..after];
        let script = list.iter().map(|l| l.trim_start()).find(|l| !l.is_empty()) == Some(command)
            && list.iter().any(|l| l.starts_with("shell: "));
        script.then_some(after)
    });
    match listed {
        Some(after) => [&step[..1], &step[after + 1..]].concat().join("\n"),
        None => step.join("\n"),
    }
}

/// How GitHub ends the group of lines that begins a step, the command it runs and its environment; what the step prints
/// comes after it.
const END: &str = "##[endgroup]";

/// How GitHub begins the lines the runner writes once the workflow's own steps are over, the post steps of the actions
/// and the clean-up.
const AFTER: [&str; 3] = [
    "##[group]Post Run ",
    "Post job cleanup.",
    "Cleaning up orphan processes",
];

/// What the job's log can identify about a section.
#[cfg_attr(test, derive(Debug, PartialEq, Eq))]
pub(super) enum SectionKind<S> {
    Header(S),
    Output { name: S, position: Option<usize> },
    Unassigned,
}

/// What the workflow's steps printed. Output before the first step is kept from its first error, where there is one.
/// Timestamps and controls are removed as in [`failed_step`].
pub(super) fn run_steps(log: &str, listed_steps: &[Step]) -> Vec<(SectionKind<String>, String)> {
    let raw: Vec<_> = log.lines().collect();
    let lines: Vec<_> = raw.iter().map(|text| line(text)).collect();
    let mut headers = output_headers(&raw, &lines, listed_steps).into_iter().peekable();
    let mut steps = Vec::new();
    let mut reading = None;
    let mut close = |reading: Option<(SectionKind<&str>, usize)>, end| {
        if let Some((kind, from)) = reading {
            let printed = lines[from..end].join("\n");
            if !printed.trim().is_empty() {
                let kind = match kind {
                    SectionKind::Header(name) => SectionKind::Header(name.to_string()),
                    SectionKind::Output { name, position } => SectionKind::Output {
                        name: name.to_string(),
                        position,
                    },
                    SectionKind::Unassigned => SectionKind::Unassigned,
                };
                steps.push((kind, printed.trim_matches('\n').to_string()));
            }
        }
    };
    let mut index = 0;
    while let Some(text) = lines.get(index) {
        if text.starts_with(STEP) {
            if let Some(Header { end, position, .. }) = headers.next_if(|header| header.at == index) {
                close(reading.take(), index);
                let name = &text["##[group]".len()..];
                close(Some((SectionKind::Header(name), index)), end + 1);
                reading = Some((SectionKind::Output { name, position }, end + 1));
                index = end + 1;
                continue;
            }
            if !matches!(reading, Some((SectionKind::Unassigned, _))) {
                close(reading.take(), index);
                reading = Some((SectionKind::Unassigned, index));
            }
        } else if matches!(reading, Some((SectionKind::Output { .. }, _)))
            && AFTER.iter().any(|after| text.starts_with(after))
        {
            close(reading.take(), index);
            reading = Some((SectionKind::Unassigned, index));
        } else if reading.is_none() && text.starts_with(ERROR) {
            reading = Some((SectionKind::Unassigned, index));
        }
        index += 1;
    }
    close(reading, lines.len());
    steps
}

/// One apparent step header and the position GitHub lists for it when the name is unique in both sources.
struct Header {
    at: usize,
    end: usize,
    form: HeaderForm,
    position: Option<usize>,
}

enum HeaderForm {
    Detailed,
    EmptyAction,
}

/// The log boundaries whose output can be named. A detailed header can stand on its own. An empty action group needs
/// a unique name in the job and log, the next position in the job, and independent timing evidence.
fn output_headers(raw: &[&str], lines: &[String], listed_steps: &[Step]) -> Vec<Header> {
    let mut positions = BTreeMap::new();
    for (position, step) in listed_steps.iter().enumerate() {
        if let Some(command) = step.name.strip_prefix("Run ") {
            positions
                .entry(command)
                .and_modify(|(unique, _)| *unique = None)
                .or_insert((step.outcome.started().then_some(position), 0usize));
        }
    }
    for command in lines.iter().filter_map(|line| line.strip_prefix(STEP)) {
        if let Some((_, count)) = positions.get_mut(command) {
            *count += 1;
        }
    }

    let apparent: Vec<_> = (lines.iter().enumerate())
        .filter_map(|(at, line)| {
            let command = line.strip_prefix(STEP)?;
            let from = at + 1;
            let end = from
                + lines[from..]
                    .iter()
                    .position(|line| line == END || line.starts_with("##[group]"))?;
            if lines[end] != END {
                return None;
            }
            let form = step_header(command, &lines[from..end])?;
            let position = match positions.get(command) {
                Some((position, 1)) => *position,
                _ => None,
            };
            Some(Header {
                at,
                end,
                form,
                position,
            })
        })
        .collect();

    // The earliest listed step of any later matching header bounds where an empty group can belong.
    let mut earliest = listed_steps.len();
    let mut later = Vec::with_capacity(apparent.len());
    for header in apparent.iter().rev() {
        later.push(earliest);
        if let Some(position) = header.position {
            earliest = earliest.min(position);
        }
    }
    let mut next = usize::from(listed_steps.first().is_some_and(|step| step.name == "Set up job"));
    let mut known_boundary = true;
    let mut headers = Vec::new();
    for (header, later) in apparent.into_iter().zip(later.into_iter().rev()) {
        if matches!(header.form, HeaderForm::Detailed)
            || header.position.is_some_and(|position| {
                known_boundary
                    && position < later
                    && listed_steps
                        .get(next..position)
                        .is_some_and(|between| between.iter().all(did_not_run))
                    && matches_step_time(raw, lines, &header, listed_steps, position)
            })
        {
            known_boundary = header.position.is_some_and(|position| position >= next);
            if let Some(position) = header.position {
                next = next.max(position + 1);
            }
            headers.push(header);
        }
    }
    headers
}

/// The header must be in the step's start second and every message must be within its reported time.
/// Where the clock cannot distinguish the surrounding steps from this section, its output stays unassigned.
fn matches_step_time(raw: &[&str], lines: &[String], header: &Header, steps: &[Step], position: usize) -> bool {
    let Some(time) = &steps[position].reported_time else {
        return false;
    };
    let log_time = |at: usize| {
        let stamp = raw[at].trim_start_matches('\u{feff}').split(' ').next()?;
        timestamp_second(stamp)
    };
    let start = *time.start();
    if log_time(header.at) != Some(start) {
        return false;
    }
    let mut finish = start;
    for (at, text) in lines.iter().enumerate().skip(header.at + 1) {
        if at > header.end && (text.starts_with(STEP) || AFTER.iter().any(|after| text.starts_with(after))) {
            break;
        }
        // The runner timestamps the start of a message. Its continuation lines share that timestamp.
        if let Some(second) = log_time(at) {
            if !time.contains(&second) {
                return false;
            }
            finish = finish.max(second);
        }
    }
    steps[..position].iter().all(|step| {
        did_not_run(step)
            || step
                .reported_time
                .as_ref()
                .is_some_and(|earlier| *earlier.end() < start)
    }) && steps[position + 1..]
        .iter()
        .all(|step| did_not_run(step) || step.reported_time.as_ref().is_some_and(|later| finish < *later.start()))
}

fn did_not_run(step: &Step) -> bool {
    matches!(step.outcome, Outcome::Queued | Outcome::Skipped)
}

/// Whether a group looks like the runner's header. A script gives its first line and shell. An action gives its
/// reference and any inputs or environment it has as indented fields.
fn step_header(command: &str, lines: &[String]) -> Option<HeaderForm> {
    let first = lines.iter().map(|line| line.trim_start()).find(|line| !line.is_empty());
    match first {
        None if action_reference(command) => Some(HeaderForm::EmptyAction),
        Some(first) if first == command => lines
            .iter()
            .any(|line| line.starts_with("shell: "))
            .then_some(HeaderForm::Detailed),
        Some("with:" | "env:") if action_reference(command) => lines
            .iter()
            .all(|line| {
                matches!(line.as_str(), "with:" | "env:")
                    || line.strip_prefix("  ").is_some_and(|field| field.contains(':'))
            })
            .then_some(HeaderForm::Detailed),
        _ => None,
    }
}

fn action_reference(command: &str) -> bool {
    command.starts_with("./")
        || command.starts_with("docker://")
        || command.split_once('@').is_some_and(|(repo, _)| repo.contains('/'))
}

/// A line of a log as a reader wants it: without the mark of UTF-8 that may begin the log, without the time GitHub
/// writes before the line, and without its control characters but tabs.
fn line(line: &str) -> String {
    // default: a line with no time stamp or byte-order mark is kept as it is, which is the point of stripping them only
    // where present.
    let line = line.strip_prefix('\u{feff}').unwrap_or(line);
    let text = match line.split_once(' ') {
        Some((stamp, rest)) if is_stamp(stamp) => rest,
        None if is_stamp(line) => "",
        _ => line,
    };
    crate::host::output::without_controls(text)
}

/// Whether a word is a time as GitHub writes one before each line of a log, `2026-11-21T09:47:49.0473549Z`: in UTC,
/// with a fraction of a second of any length or none.
fn is_stamp(word: &str) -> bool {
    let Some(rest) = word.strip_suffix('Z') else {
        return false;
    };
    let (whole, fraction) = match rest.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (rest, None),
    };
    let form = "dddd-dd-ddTdd:dd:dd";
    let shaped = whole.len() == form.len()
        && (whole.chars().zip(form.chars())).all(|(c, f)| if f == 'd' { c.is_ascii_digit() } else { c == f });
    shaped && fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_steps(log: &str, listed_steps: &[Step]) -> Vec<(Option<String>, String)> {
        super::run_steps(log, listed_steps)
            .into_iter()
            .map(|(kind, text)| match kind {
                SectionKind::Output { name, .. } => (Some(name), text),
                SectionKind::Header(_) | SectionKind::Unassigned => (None, text),
            })
            .collect()
    }

    fn reported_time(start: i64, finish: i64) -> std::ops::RangeInclusive<i64> {
        let base = timestamp_second("2026-11-21T09:00:00Z").unwrap();
        base + start..=base + finish
    }

    #[test]
    fn an_empty_action_group_cannot_belong_to_a_step_that_precedes_the_script() {
        let action = "Run example/report@v1";
        let listed_steps = [(action, 3, 4), ("Run echo benchmark", 5, 6)].map(|(name, start, finish)| Step {
            name: name.to_string(),
            outcome: Outcome::Passed,
            took: Some(1),
            reported_time: Some(reported_time(start, finish)),
        });
        let log = "\
            ##[group]Run ./first.sh\n\
            ./first.sh\n\
            shell: bash\n\
            ##[endgroup]\n\
            ##[group]Run echo benchmark\n\
            echo benchmark\n\
            shell: bash\n\
            ##[endgroup]\n\
            2026-11-21T09:00:03.100Z ##[group]Run example/report@v1\n\
            2026-11-21T09:00:03.200Z ##[endgroup]\n\
            2026-11-21T09:00:03.300Z benchmark result\n";
        let sections = run_steps(log, &listed_steps);
        assert_eq!(
            sections.last(),
            Some(&(None, format!("##[group]{action}\n##[endgroup]\nbenchmark result"))),
            "{sections:?}"
        );
    }

    #[test]
    fn an_empty_action_group_printed_before_the_next_step_has_no_step_name() {
        let action = "Run example/report@v1";
        let listed_steps = [("Run ./bench.sh", 0, 2), (action, 3, 4)].map(|(name, start, finish)| Step {
            name: name.to_string(),
            outcome: Outcome::Passed,
            took: Some(1),
            reported_time: Some(reported_time(start, finish)),
        });
        let log = "\
            2026-11-21T09:00:00.100Z ##[group]Run ./bench.sh\n\
            2026-11-21T09:00:00.200Z ./bench.sh\n\
            2026-11-21T09:00:00.300Z shell: bash\n\
            2026-11-21T09:00:00.400Z ##[endgroup]\n\
            2026-11-21T09:00:01.100Z ##[group]Run example/report@v1\n\
            2026-11-21T09:00:01.200Z ##[endgroup]\n\
            2026-11-21T09:00:01.300Z benchmark result\n\
            2026-11-21T09:00:03.100Z ##[group]Run ./write-report.sh\n\
            2026-11-21T09:00:03.200Z ./write-report.sh\n\
            2026-11-21T09:00:03.300Z shell: bash\n\
            2026-11-21T09:00:03.400Z ##[endgroup]\n\
            2026-11-21T09:00:03.500Z script output\n";
        let sections = run_steps(log, &listed_steps);
        assert!(
            sections.contains(&(None, format!("##[group]{action}\n##[endgroup]\nbenchmark result"))),
            "{sections:?}"
        );
        assert!(
            sections.contains(&(Some("Run ./write-report.sh".to_string()), "script output".to_string())),
            "{sections:?}"
        );
    }

    #[test]
    fn an_empty_action_group_after_a_script_needs_a_confirmed_place_in_the_job() {
        let action = "Run example/report@v1";
        let mut listed_steps =
            [("Set up job", 0, 0), ("Run echo benchmark", 1, 2), (action, 3, 4)].map(|(name, start, finish)| Step {
                name: name.to_string(),
                outcome: Outcome::Passed,
                took: Some(1),
                reported_time: Some(reported_time(start, finish)),
            });
        let log = "\
            2026-11-21T09:00:01.100Z ##[group]Run echo benchmark\n\
            2026-11-21T09:00:01.200Z echo benchmark\n\
            2026-11-21T09:00:01.300Z shell: bash\n\
            2026-11-21T09:00:01.400Z ##[endgroup]\n\
            2026-11-21T09:00:03.100Z ##[group]Run example/report@v1\n\
            2026-11-21T09:00:03.200Z ##[endgroup]\n\
            2026-11-21T09:00:03.300Z report result\n";
        assert_eq!(
            run_steps(log, &listed_steps).pop(),
            Some((Some(action.to_string()), "report result".to_string()))
        );

        listed_steps[0].name = "Run echo first".to_string();
        let out_of_order = format!("{log}##[group]Run echo first\necho first\nshell: bash\n##[endgroup]\n");
        let unassigned = (None, format!("##[group]{action}\n##[endgroup]\nreport result"));
        assert!(run_steps(&out_of_order, &listed_steps).contains(&unassigned));

        listed_steps[0].name = "Set up job".to_string();
        listed_steps[1].reported_time = Some(reported_time(1, 3));
        assert_eq!(run_steps(log, &listed_steps).pop().as_ref(), Some(&unassigned));

        listed_steps[1].reported_time = Some(reported_time(1, 2));
        let late_output = log.replace("09:00:03.300Z", "09:00:05.300Z");
        assert_eq!(run_steps(&late_output, &listed_steps).pop().as_ref(), Some(&unassigned));

        let timing = listed_steps[2].reported_time.take();
        assert_eq!(run_steps(log, &listed_steps).pop().as_ref(), Some(&unassigned));
        listed_steps[2].reported_time = timing;

        listed_steps[1].name = "A custom script name".to_string();
        assert_eq!(run_steps(log, &listed_steps).pop(), Some(unassigned));
    }

    #[test]
    fn an_empty_action_group_checks_each_messages_time_and_keeps_its_continuations() {
        let action = "Run example/report@v1";
        let listed_steps = [Step {
            name: action.to_string(),
            outcome: Outcome::Passed,
            took: Some(1),
            reported_time: Some(reported_time(3, 4)),
        }];
        let header = "\
            2026-11-21T09:00:03.100Z ##[group]Run example/report@v1\n\
            2026-11-21T09:00:03.200Z ##[endgroup]\n";
        let rolled_back =
            format!("{header}2026-11-21T09:00:05.100Z intermediate result\n2026-11-21T09:00:04.100Z final result\n");
        assert_eq!(
            run_steps(&rolled_back, &listed_steps),
            [(
                None,
                format!("##[group]{action}\n##[endgroup]\nintermediate result\nfinal result")
            )]
        );

        let multiline = format!("{header}2026-11-21T09:00:04.100Z row one\nrow two\n");
        assert_eq!(
            run_steps(&multiline, &listed_steps).pop(),
            Some((Some(action.to_string()), "row one\nrow two".to_string()))
        );

        let mut with_next = listed_steps.to_vec();
        with_next.push(Step {
            name: "Run echo next".to_string(),
            outcome: Outcome::Passed,
            took: Some(1),
            reported_time: Some(reported_time(4, 5)),
        });
        let overlap = rolled_back
            .replace("09:00:05.100Z", "09:00:04.200Z")
            .replace("09:00:04.100Z", "09:00:03.300Z");
        assert_eq!(
            run_steps(&overlap, &with_next),
            [(
                None,
                format!("##[group]{action}\n##[endgroup]\nintermediate result\nfinal result")
            )]
        );
    }

    // With no error in it, a log's last step runs to its end; with no step begun, what failed is the log from its
    // start, the runner's own error ending it. A long step is given whole, an error in its middle included, and the
    // error that ended it last. Microseconds; the test of the host holds a whole log of a job, and this one the edges
    // of it.
    #[test]
    fn a_log_with_no_error_gives_its_last_step_one_with_no_step_its_start_and_a_long_step_whole() {
        let log = "2026-11-21T09:00:00.1Z ##[group]Run first\n2026-11-21T09:00:01Z one\n\
                   2026-11-21T09:00:02.0000000Z ##[group]Run second\n2026-11-21T09:00:03.0000000Z\n\
                   2026-11-21T09:00:03.0000000Z two\n";
        assert_eq!(failed_step(log), "##[group]Run second\n\ntwo");
        let log = "\u{feff}2026-11-21T09:00:00.0000000Z Current runner version: '2.329.0'\n\
                   2026-11-21T09:00:01.0000000Z ##[error]The runner could not download the action.\n\
                   2026-11-21T09:00:02.0000000Z Cleaning up orphan processes\n";
        assert_eq!(
            failed_step(log),
            "Current runner version: '2.329.0'\n##[error]The runner could not download the action."
        );
        let lines: String = (0..1000)
            .map(|n| match n {
                500 => "2026-11-21T09:00:00.0000000Z error: Whole.lean:5:1: the middle one\n".to_string(),
                n => format!("2026-11-21T09:00:00.0000000Z line {n:04}\n"),
            })
            .collect();
        let log = format!(
            "2026-11-21T09:00:00.0000000Z ##[group]Run first\n{lines}2026-11-21T09:00:01.0000000Z ##[error]Process completed with exit code 1.\n"
        );
        let given = failed_step(&log);
        assert!(given.len() > 4000, "{}", given.len());
        assert!(given.starts_with("##[group]Run first\nline 0000\n"), "{given}");
        assert!(given.contains("\nerror: Whole.lean:5:1: the middle one\n"), "{given}");
        assert!(
            given.ends_with("line 0999\n##[error]Process completed with exit code 1."),
            "{given}"
        );
    }

    // Only GitHub's own list of a script leaves the text: a group a tool printed, an action's inputs, and a list with no
    // end stay. Microseconds; the test above holds a script's list.
    #[test]
    fn a_failed_step_keeps_a_group_that_is_not_the_list_of_its_script() {
        for log in [
            "##[group]Run diagnostics\nfirst error: missing input\n##[endgroup]\n##[error]exit code 1.",
            "##[group]Run actions/cache@v4\nwith:\n  key: lean-7\n##[endgroup]\n##[error]no such key",
            "##[group]Run make\nmake\nshell: bash\nno end\n##[error]exit code 2.",
        ] {
            assert_eq!(failed_step(log), log);
        }
        let listed = "##[group]Run make\nmake\nmake all\nshell: bash\nenv:\n  CI: true\n##[endgroup]\nbroke\n##[error]exit code 2.";
        assert_eq!(failed_step(listed), "##[group]Run make\nbroke\n##[error]exit code 2.");
        let local = "##[group]Run ./time.sh\n./time.sh\nshell: bash\n##[endgroup]\nbroke\n##[error]exit code 2.";
        assert_eq!(
            failed_step(local),
            "##[group]Run ./time.sh\nbroke\n##[error]exit code 2."
        );
    }

    // Output follows its recognized headers in order. Early setup is left out, and cleanup after a step stands
    // as unattributed output. A step keeps its error line, with timestamps and colour escapes taken out.
    // Microseconds; the test of the host holds a job's log read through the API, and this one the edges of it.
    #[test]
    fn a_job_log_keeps_step_output_and_unassigned_cleanup_lines_after_a_step() {
        let lines = [
            "Current runner version: '2.329.0'",
            "##[group]Runner Image",
            "Image: ubuntu-24.04",
            "##[endgroup]",
            "##[group]Run actions/checkout@3d3c42e5",
            "with:",
            "  persist-credentials: false",
            "##[endgroup]",
            "##[group]Run ./bench.sh",
            "./bench.sh",
            "shell: /usr/bin/bash -e {0}",
            "##[endgroup]",
            "",
            "install A: 41 ms",
            "\x1b[1minstall B: 57 ms\x1b[0m",
            "##[group]Run echo done",
            "echo done",
            "shell: /usr/bin/bash -e {0}",
            "##[endgroup]",
            "done",
            "##[error]Process completed with exit code 1.",
            "Cleaning up orphan processes in the fixture",
            "result: 41 ms",
            "##[group]Post Run actions/checkout@3d3c42e5",
            "git config --unset-all",
            "##[endgroup]",
            "Post job cleanup.",
            "[command]/usr/bin/git version",
            "Cleaning up orphan processes",
        ];
        let log: String = (lines.iter().enumerate())
            .map(|(n, line)| format!("2026-11-21T09:00:{n:02}.0000000Z {line}\n"))
            .collect();
        assert_eq!(
            super::run_steps(&log, &[]),
            [
                (
                    SectionKind::Header("Run actions/checkout@3d3c42e5".to_string()),
                    "##[group]Run actions/checkout@3d3c42e5\nwith:\n  persist-credentials: false\n##[endgroup]"
                        .to_string(),
                ),
                (
                    SectionKind::Header("Run ./bench.sh".to_string()),
                    "##[group]Run ./bench.sh\n./bench.sh\nshell: /usr/bin/bash -e {0}\n##[endgroup]".to_string(),
                ),
                (
                    SectionKind::Output {
                        name: "Run ./bench.sh".to_string(),
                        position: None
                    },
                    "install A: 41 ms\ninstall B: 57 ms".to_string()
                ),
                (
                    SectionKind::Header("Run echo done".to_string()),
                    "##[group]Run echo done\necho done\nshell: /usr/bin/bash -e {0}\n##[endgroup]".to_string(),
                ),
                (
                    SectionKind::Output {
                        name: "Run echo done".to_string(),
                        position: None
                    },
                    "done\n##[error]Process completed with exit code 1.".to_string()
                ),
                (
                    SectionKind::Unassigned,
                    "Cleaning up orphan processes in the fixture\nresult: 41 ms\n\
                     ##[group]Post Run actions/checkout@3d3c42e5\ngit config --unset-all\n\
                     ##[endgroup]\nPost job cleanup.\n[command]/usr/bin/git version\nCleaning up orphan processes"
                        .to_string(),
                ),
            ]
        );
        assert!(run_steps("", &[]).is_empty());
        assert!(run_steps("2026-11-21T09:00:00.0000000Z Cleaning up orphan processes\n", &[]).is_empty());
    }

    // Only GitHub's time is taken from the start of a line: a word the job printed that only looks like one is kept.
    #[test]
    fn only_githubs_time_is_taken_from_a_line() {
        for (given, kept) in [
            ("2026-11-21T09:00:00Z x", "x"),
            ("2026-11-21 x", "2026-11-21 x"),
            ("2026-11-21T09:00:00.Z x", "2026-11-21T09:00:00.Z x"),
            ("2026-11-21T09:00:00+01:00 x", "2026-11-21T09:00:00+01:00 x"),
        ] {
            assert_eq!(line(given), kept);
        }
    }
}
