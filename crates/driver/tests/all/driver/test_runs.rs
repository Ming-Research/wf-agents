//! The datum of the calls of `run_tests`: the engine writes a version of it for each call as the call ends, with what
//! the call asked for and the whole result it gave, and keeps that result once, the call's own record pointing into the
//! version.

use decide::{BlockId, HaltId};
use engine::Ask;
use flow::{Compiled, Has, Source, compile};

use super::*;

/// A flow of a cell that asks for calls and reads the datum of them, and the merge after it.
fn runs() -> Compiled {
    runs_from(
        driver::timed::TEST_RUNS,
        "call = \"Call {n}, asked as {request}. It gave:\\n{result}\"\n",
    )
}

/// The flow of [`runs`] whose datum of the calls comes from this source, written in these words: a record of entries,
/// given as its latest entries, as the repository's data of the calls are.
pub(super) fn runs_from(from: &str, writes: &str) -> Compiled {
    let flow = r#"
        name = "runs"
        order = ["write", "merge"]
        [limits]
        runs = 3
        returns = 8
        calls = 8
        leaves = 3
    "#;
    let waits = flow::waits_file();
    let merge_act = flow::act_file("merge");
    let calls = format!("from = \"{from}\"\nrecords_entries = true\n\n[writes]\n{writes}");
    let parts = [
        (waits.as_str(), include_str!("../../../../../flow/agents/waits.toml")),
        (
            merge_act.as_str(),
            include_str!("../../../../../flow/agents/acts/merge.toml"),
        ),
        ("lines/main.toml", ""),
        ("blocks/text.toml", ""),
        ("blocks/merged.toml", "shown = true\n"),
        START_BLOCK,
        ("blocks/calls.toml", calls.as_str()),
    ];
    let write = r#"
        title = "Write"
        kind = "agent"
        line = "main"
        task = "Write the text, running the tests."
        watches = ["start"]
        reads = ["calls"]
        outputs = ["text"]

        [kinds]
        start = "last_and_latest"
        calls = { latest_entries = 2 }
    "#;
    let merge = r#"
        title = "Merge"
        kind = "engine"
        act = "merge"
        watches = ["text"]
        outputs = ["merged"]
    "#;
    let source = Source {
        flow: flow.to_string(),
        cells: [
            ("write".to_string(), write.to_string()),
            ("merge".to_string(), merge.to_string()),
        ]
        .into(),
        files: test_support::texts(&parts),
    };
    let has = Has {
        sources: [driver::START.to_string(), from.to_string()].into(),
        acts: ["merge".to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has).expect("the flow compiles")
}

/// The versions of the datum, as their content.
pub(super) fn versions(h: &H, work: WorkNumber) -> Vec<String> {
    let kept = h.d().work(work).expect("the work").work;
    let block = BlockId::from("calls");
    (kept.records.written.iter())
        .filter(|w| w.block == block)
        .map(|w| {
            kept.contents[&(block.clone(), w.at)]
                .read()
                .expect("the text is held")
                .to_string()
        })
        .collect()
}

/// The run of the work asks for this tool with this input, and the call has this result.
pub(super) fn calls(h: &mut H, work: WorkNumber, tool: &str, input: &str, result: &str) -> HaltId {
    let ask = Ask::Tool {
        name: tool.to_string(),
        input: input.to_string(),
    };
    h.returns(work, Came::asks(vec![ask]));
    let call = h
        .d()
        .work(work)
        .expect("the work")
        .work
        .records
        .halted
        .last()
        .expect("the call")
        .halt;
    h.on(
        work,
        Event::Done {
            halt: call,
            result: result.to_string(),
        },
    );
    call
}

/// The call's result is read whole, byte for byte, and the work holds it once: its record of the result is not the text
/// itself, which a version of the datum holds.
pub(super) fn kept_once(h: &H, work: WorkNumber, call: HaltId, result: &str) {
    let kept = h.d().work(work).expect("the work").work;
    assert_eq!(
        kept.result_text(call).expect("the text is held").as_deref(),
        Some(result),
        "read whole"
    );
    let held = kept.results[&call].read().expect("the text is held");
    assert!(
        !held.contains(result) && held.len() < 200,
        "the record of the result points into the version: {} bytes",
        held.len()
    );
}

// A call of the tool that runs the tests is written as it ends, whole and as it was asked, and each call after it is
// another version: the first stays as it was. A call of another tool is no version.
#[test]
fn each_call_of_the_tests_is_a_version_with_what_it_asked_for_and_gave_and_no_other_tool_is() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    assert_eq!(
        versions(&h, work),
        Vec::<String>::new(),
        "nothing is said before a call ends"
    );
    calls(
        &mut h,
        work,
        driver::timed::RUN_TESTS,
        r#"{"tests":["a"]}"#,
        "a passed.\n\n",
    );
    let first = "Call 1, asked as {\"tests\":[\"a\"]}. It gave:\na passed.\n\n";
    assert_eq!(versions(&h, work), [first], "the result is whole, as it came");
    calls(&mut h, work, "query", r#"{"sql":"select 1"}"#, "1");
    calls(&mut h, work, driver::timed::FORK, "{}", "found:\nTwo.");
    assert_eq!(
        versions(&h, work),
        [first],
        "a call of another tool, `fork` among them, is no version"
    );
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "Nothing was run: {n}");
    let second = "Call 2, asked as {}. It gave:\nNothing was run: {n}";
    assert_eq!(
        versions(&h, work),
        [first.to_string(), second.to_string()],
        "a call of the tests is a version of its own, counted among the calls of the tests alone, and what stands in a \
         result is not filled again"
    );
}

// The engine starting again writes no version a call already has: the next call is the next version, and not the
// calls before it again, and each result is read as it came.
#[test]
fn a_call_is_written_once_however_often_the_engine_starts_again() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let one = calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "one");
    h.restart();
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "two");
    h.restart();
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "three");
    assert_eq!(
        versions(&h, work),
        [
            "Call 1, asked as {}. It gave:\none",
            "Call 2, asked as {}. It gave:\ntwo",
            "Call 3, asked as {}. It gave:\nthree",
        ]
    );
    kept_once(&h, work, one, "one");
}

// A result longer than any bound a round is given is whole in its version, its end included, and is kept once: what
// stands before it, a request that reads like the place of the result among it, moves no part of it.
#[test]
fn a_long_result_is_kept_once_whole_in_its_version() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let long = format!("{}é the last line\n", "state\n".repeat(20_000));
    let request = r#"{"tests":["{result}"]}"#;
    let call = calls(&mut h, work, driver::timed::RUN_TESTS, request, &long);
    assert_eq!(
        versions(&h, work),
        [format!("Call 1, asked as {request}. It gave:\n{long}")]
    );
    kept_once(&h, work, call, &long);
    h.restart();
    kept_once(&h, work, call, &long);
}

// The words of the repository's own files hold the call's number, its request and its result in their places, for both
// data of calls, and what stands in a result is not filled again. The engine leaves a place it does not know as it is
// written, so a place misspelled in a file fails here and not in a running engine.
#[test]
fn with_the_repositorys_files_each_call_is_written_in_the_datums_words() {
    let file = |name: &str| {
        let path = format!("{}/../../flow/data/{name}.toml", env!("CARGO_MANIFEST_DIR"));
        std::fs::read_to_string(path).expect("the datum's file")
    };
    let data = [
        (driver::timed::TEST_RUNS, driver::timed::RUN_TESTS),
        (driver::timed::FORK_RUNS, driver::timed::FORK),
    ];
    for (datum, tool) in data {
        let text = file(datum);
        let (_, writes) = text.split_once("[writes]\n").expect("the datum's file has its writes");
        let mut h = H::with(vec![runs_from(datum, writes)]);
        let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
        let request = r#"{"a":1}"#;
        let result = "the {n}th of {request}\n";
        calls(&mut h, work, tool, request, result);
        let of = match tool == driver::timed::FORK {
            true => "`fork`",
            false => "`run_tests`",
        };
        assert_eq!(
            versions(&h, work),
            [format!("Call 1 of {of}, asked as {request}. It gave:\n{result}")]
        );
    }
}

// A result that comes after its work has ended writes no version, and the call's record holds the text.
#[test]
fn a_result_that_comes_after_the_work_ended_is_kept_in_the_calls_record_and_writes_no_version() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let ask = Ask::Tool {
        name: driver::timed::RUN_TESTS.to_string(),
        input: "{}".to_string(),
    };
    h.returns(work, Came::asks(vec![ask]));
    let call = (h.d().work(work).expect("the work").work.records.halted.last())
        .expect("the call")
        .halt;
    h.on(work, Event::Cancelled { why: None });
    h.on(
        work,
        Event::Done {
            halt: call,
            result: "Withdrawn.".to_string(),
        },
    );
    assert_eq!(versions(&h, work), Vec::<String>::new());
    let kept = h.d().work(work).expect("the work").work;
    assert_eq!(&*kept.results[&call].read().expect("the text is held"), "Withdrawn.");
}
