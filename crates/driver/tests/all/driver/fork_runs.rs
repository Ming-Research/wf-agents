//! The datum of the calls of `fork`, written as that of the calls of `run_tests` is (`test_runs`): a version for each
//! call as it ends, with what it asked for and the result it gave, whole, and once however often the engine starts again.

use flow::Compiled;

use super::test_runs::{calls, runs_from, versions};
use super::*;

/// The flow of the calls' datum, whose versions come from the source of the calls of `fork`.
fn runs() -> Compiled {
    runs_from(
        driver::timed::FORK_RUNS,
        "call = \"Call {n} of `fork`, asked as {request}. It gave:\\n{result}\"\n",
    )
}

// A call of the tool that asks a fork is written as it ends, as it was asked and with what it gave; each call after it is
// a version of its own, counted among the calls of `fork` alone, and a call of another tool, `run_tests` among them, is
// none. A result longer than a round of the tests is given is kept whole, since the datum is for the test review to
// judge what the fork gave by. Fails where a call writes no version, where another tool's call is counted, or where a
// long result is cut.
#[test]
fn each_call_of_fork_is_a_version_with_what_it_asked_for_and_the_whole_result_and_no_other_tool_is() {
    let mut h = H::with(vec![runs()]);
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
    let long = format!("found:\n{}", "x".repeat(30_000));
    calls(&mut h, work, driver::timed::FORK, "{}", &long);
    assert_eq!(
        versions(&h, work),
        [first, format!("Call 2 of `fork`, asked as {{}}. It gave:\n{long}")],
        "the second call is the second version, and its result is whole"
    );
}

// The engine starting again writes no version a call already has: the next call is the next version.
#[test]
fn a_call_of_fork_is_written_once_however_often_the_engine_starts_again() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    calls(&mut h, work, driver::timed::FORK, "{}", "one");
    h.restart();
    calls(&mut h, work, driver::timed::FORK, "{}", "two");
    h.restart();
    assert_eq!(
        versions(&h, work),
        [
            "Call 1 of `fork`, asked as {}. It gave:\none",
            "Call 2 of `fork`, asked as {}. It gave:\ntwo",
        ]
    );
}
