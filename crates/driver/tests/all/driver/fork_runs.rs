//! The datum of the calls of `fork`, written as that of the calls of `run_tests` is (`test_runs`): a version for each
//! call as it ends, with what it asked for and the whole result it gave, kept once. How many versions a call has after
//! the engine starts again is counted from the records for every source alike, and
//! `test_runs::a_call_is_written_once_however_often_the_engine_starts_again` is its test.

use flow::Compiled;

use super::test_runs::{calls, kept_once, runs_from, versions};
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
// none. Fails where a call writes no version, or where another tool's call is counted.
#[test]
fn each_call_of_fork_is_a_version_with_what_it_asked_for_and_gave_and_no_other_tool_is() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    assert_eq!(
        versions(&h, work),
        Vec::<String>::new(),
        "nothing is said before a call ends"
    );
    let request = r#"{"work":2,"run":1,"into":"found","question":"Which?"}"#;
    calls(&mut h, work, driver::timed::FORK, request, "found:\nTwo.\n\n");
    let first = format!("Call 1 of `fork`, asked as {request}. It gave:\nfound:\nTwo.\n\n");
    assert_eq!(versions(&h, work), [first.as_str()], "the result is whole, as it came");
    // The flow has no datum for the calls of `run_tests`, so the call's record keeps the result itself.
    let tests = calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "a passed.");
    let kept = h.d().work(work).expect("the work").work;
    assert_eq!(&*kept.results[&tests].read().expect("the text is held"), "a passed.");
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

// A result longer than the bound a round of the asking cell is given is whole in its version, and kept once.
#[test]
fn a_long_result_of_fork_is_kept_once_whole_in_its_version() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let long = format!("found:\n{}the last line", "a finding\n".repeat(3_000));
    let call = calls(&mut h, work, driver::timed::FORK, "{}", &long);
    assert_eq!(
        versions(&h, work),
        [format!("Call 1 of `fork`, asked as {{}}. It gave:\n{long}")]
    );
    kept_once(&h, work, call, &long);
}
