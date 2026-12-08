//! The datum of the calls of `fork`, written as that of the calls of `run_tests` is (`test_runs`): a version for each
//! call as it ends, with what it asked for and the result it gave, as the cell that asked was given it. How many versions
//! a call has after the engine starts again is counted from the records for every source alike, and
//! `test_runs::a_call_is_written_once_however_often_the_engine_starts_again` is its test.

use flow::Compiled;

use super::test_runs::{calls, runs_from, versions};
use super::*;

/// The flow of the calls' datum, whose versions come from the source of the calls of `fork`.
fn runs() -> Compiled {
    runs_from(
        driver::timed::FORK_RUNS,
        "call = \"Call {n} of `fork`, asked as {request}. It gave:\\n{result}\"\n\
         cut = \"(cut: {given} of {size})\"\n",
    )
}

/// The tool `fork` as the repository's file says it.
fn fork_tool() -> flow::agents::Tool {
    let file = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/fork.toml"
    ));
    toml::from_str(file).expect("the file of fork reads")
}

// A call of the tool that asks a fork is written as it ends, as it was asked and with what it gave; each call after it is
// a version of its own, counted among the calls of `fork` alone, and a call of another tool, `run_tests` among them, is
// none. Fails where a call writes no version, or where another tool's call is counted.
#[test]
fn each_call_of_fork_is_a_version_with_what_it_asked_for_and_gave_and_no_other_tool_is() {
    let mut h = H::with(vec![runs()]);
    h.fork_tool = Some(fork_tool());
    h.restart();
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    assert_eq!(
        versions(&h, work),
        Vec::<String>::new(),
        "nothing is said before a call ends"
    );
    let request = r#"{"work":2,"run":1,"into":"found","question":"Which?"}"#;
    calls(&mut h, work, driver::timed::FORK, request, "found:\nTwo.\n\n");
    let first = format!("Call 1 of `fork`, asked as {request}. It gave:\nfound:\nTwo.");
    assert_eq!(
        versions(&h, work),
        [first.as_str()],
        "the result's end of whitespace is left off"
    );
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "a passed.");
    calls(&mut h, work, "query", r#"{"sql":"select 1"}"#, "1");
    assert_eq!(
        versions(&h, work),
        [first.as_str()],
        "a call of another tool is no version"
    );
    calls(&mut h, work, driver::timed::FORK, "{}", "found:\nThree.");
    assert_eq!(
        versions(&h, work),
        [
            first.as_str(),
            "Call 2 of `fork`, asked as {}. It gave:\nfound:\nThree."
        ],
        "the second call is the second version"
    );
}

// A result longer than the tool's bound is a version cut as the cell that asked was given it: at the bound, at a whole
// character, with the datum's own words and no file; one no longer than the bound is whole, with its trailing blanks
// left off; and the records keep the result whole. Fails where a long result is written whole, which would give the test
// review more than the cell that asked was given.
#[test]
fn a_result_over_the_tools_bound_is_cut_in_the_version_with_the_datums_words() {
    let mut h = H::with(vec![runs()]);
    let mut tool = fork_tool();
    tool.given = Some(flow::agents::ResultGiven {
        bound: 20,
        cut: "(cut here, the rest is in {file})".to_string(),
        cut_each: String::new(),
    });
    h.fork_tool = Some(tool);
    h.restart();
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let long = format!("{}é{}", "a".repeat(19), "b".repeat(30));
    calls(&mut h, work, driver::timed::FORK, "{}", &long);
    calls(
        &mut h,
        work,
        driver::timed::FORK,
        "{}",
        &format!("{}\n\n", "c".repeat(10)),
    );
    assert_eq!(
        versions(&h, work),
        [
            format!(
                "Call 1 of `fork`, asked as {{}}. It gave:\n{}\n\n(cut: 19 of 51)",
                "a".repeat(19)
            ),
            format!("Call 2 of `fork`, asked as {{}}. It gave:\n{}", "c".repeat(10)),
        ]
    );
    let kept = h.d().work(work).expect("the work").work;
    assert!(
        kept.results.values().any(|r| **r == *long),
        "the whole result is kept in the work's records"
    );
}

// With the repository's own files, the tool's `fork.toml` and the datum's `fork_runs.toml`, a result over the tool's bound
// (12000 bytes, as its file says) is a version cut at that bound with the datum's own `cut` words, naming the bytes given
// and the bytes the result is whole and no file; one at the bound is whole. The words are read from the datum's file, so
// that a place the engine does not fill, or a word the file lacks, fails here and not in a running engine: the engine
// leaves a place it does not know as it is written, so the expected words are checked to hold none. Fails where the
// version holds the whole result, a result at the bound is cut, or the datum's `cut` words keep a place the engine does
// not fill.
#[test]
fn with_the_repositorys_files_a_result_over_the_tools_bound_is_cut_in_the_version_in_the_datums_words() {
    let file = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../flow/data/fork_runs.toml"));
    let (_, writes) = file.split_once("[writes]\n").expect("the datum's file has its writes");
    let table: toml::Table = toml::from_str(file).expect("the datum's file reads");
    let cut = table["writes"]["cut"].as_str().expect("the datum says its cut");
    let tool = fork_tool();
    let bound = tool
        .given
        .as_ref()
        .expect("the tool's file says how much of a result is given")
        .bound;
    assert_eq!(bound, 12_000, "the tool's file says its bound");
    let mut h = H::with(vec![runs_from(driver::timed::FORK_RUNS, writes)]);
    h.fork_tool = Some(tool);
    h.restart();
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let whole = "a".repeat(bound);
    let long = format!("{whole}b{}", "c".repeat(2_999));
    calls(&mut h, work, driver::timed::FORK, "{}", &whole);
    calls(&mut h, work, driver::timed::FORK, "{}", &long);
    let size = long.len().to_string();
    let words = cut.replace("{given}", &bound.to_string()).replace("{size}", &size);
    assert!(
        !words.contains(['{', '}']),
        "the datum's `cut` words keep a place the engine does not fill: {words}"
    );
    assert_eq!(
        versions(&h, work),
        [
            format!("Call 1 of `fork`, asked as {{}}. It gave:\n{whole}"),
            format!("Call 2 of `fork`, asked as {{}}. It gave:\n{whole}\n\n{words}"),
        ]
    );
}
