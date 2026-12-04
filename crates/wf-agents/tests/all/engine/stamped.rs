//! The engine's log, as a real engine writes it: every line, from the first to the last, begins with the time it was
//! written, in UTC.

use std::process::Command;

use crate::engine::{Engine, Place, SCRIPT, is_time};

/// The time now in UTC as the operating system's own `date` tells it: `2026-12-03T08:15:43Z`.
fn date() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .expect("date runs");
    assert!(out.status.success(), "date failed");
    String::from_utf8(out.stdout)
        .expect("date gives text")
        .trim()
        .to_string()
}

/// The lines the engine's log gave since it started, to its end.
fn whole_log(engine: &mut Engine) -> Vec<String> {
    let mut lines: Vec<String> = engine.said_as_it_started.lines().map(str::to_string).collect();
    loop {
        let line = engine.log_line();
        if line.is_empty() {
            return lines;
        }
        lines.push(line.trim_end_matches('\n').to_string());
    }
}

/// Every line begins with a time that lies between the two the operating system gave, and the times do not go back.
fn assert_each_line_is_stamped_in_utc(log: &[String], not_before: &str, not_after: &str) {
    assert!(!log.is_empty(), "the engine said nothing");
    let mut last = not_before.to_string();
    for line in log {
        let time = line.split_once(' ').map_or("", |(time, _)| time);
        assert!(
            is_time(time),
            "a line of the log without its time: {line:?} in {log:#?}"
        );
        assert!(
            time >= last.as_str() && time <= not_after,
            "{line:?} is stamped outside the time of the run, {not_before} to {not_after}, or before the line before it"
        );
        last = time.to_string();
    }
}

// Every line a real engine writes in its whole run, those it says as it starts, the one that says where it serves and
// the ones as it stops, begins with the time in UTC it was written at, as `date -u` tells the time (a line written in
// local time, or at the time the engine started, or without one, is wrong), for a stop the owner asks for and for a
// signal that ends the program. The tests of the engine that follow a run take the times off before they read it, so that
// a line without a time passes them. Fails where one line of either run goes without its time, or has another's.
#[test]
fn every_line_of_the_log_of_a_whole_run_begins_with_its_time_in_utc() {
    for by_signal in [false, true] {
        let place = Place::new(SCRIPT);
        let not_before = date();
        let mut engine = Engine::start(&place);
        engine.says(&["list"]);
        if by_signal {
            engine.signal(rustix::process::Signal::TERM);
        } else {
            engine.says(&["stop"]);
        }
        assert!(engine.ended().success());
        let log = whole_log(&mut engine);
        let not_after = date();
        assert_each_line_is_stamped_in_utc(&log, &not_before, &not_after);
        let said = log.join("\n");
        assert!(said.contains("launch 1"), "the log says which launch it is: {said}");
        assert!(said.contains("The engine stopped"), "the log says it stopped: {said}");
    }
}
