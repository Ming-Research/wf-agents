//! The datum of the calls of `run_tests`: the engine writes a version of it for each call as the call ends, with what
//! the call asked for and the result it was given, and writes a call once however often the engine starts again.

use decide::BlockId;
use engine::Ask;
use flow::{Compiled, Has, Source, compile};

use super::*;

/// A flow of a cell that asks for calls and reads the datum of them, and the merge after it.
fn runs() -> Compiled {
    runs_from(
        driver::timed::TEST_RUNS,
        "call = \"Call {n}, asked as {request}. It gave:\\n{result}\"\n\
         cut = \"(cut: {given} of {size})\"\n",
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
        effort = "high"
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
        .map(|w| kept.contents[&(block.clone(), w.at)].to_string())
        .collect()
}

/// The run of the work asks for this tool with this input, and the call has this result.
pub(super) fn calls(h: &mut H, work: WorkNumber, tool: &str, input: &str, result: &str) {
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
    let first = r#"Call 1, asked as {"tests":["a"]}. It gave:
a passed."#;
    assert_eq!(
        versions(&h, work),
        [first],
        "the result's end of whitespace is left off"
    );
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
// calls before it again.
#[test]
fn a_call_is_written_once_however_often_the_engine_starts_again() {
    let mut h = H::with(vec![runs()]);
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", "one");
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
}

/// The tool `run_tests` as the repository's file says it.
fn run_tests_tool() -> flow::agents::Tool {
    let file = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../flow/agents/tools/run_tests.toml"
    ));
    toml::from_str(file).expect("the file of run_tests reads")
}

// A result longer than the tool's bound is a version cut as the engineer's round is given it: at the bound, at a whole
// character, with the datum's own words and no file; one no longer than the bound is whole, with its trailing blanks left off.
#[test]
fn a_result_over_the_tools_bound_is_cut_in_the_version_with_the_datums_words() {
    let mut h = H::with(vec![runs()]);
    let mut tool = run_tests_tool();
    tool.given = Some(flow::agents::ResultGiven {
        bound: 20,
        cut: "(cut here, the rest is in {file})".to_string(),
        cut_each: "(some tests are cut above; the whole is in {file})".to_string(),
    });
    h.tests_tool = Some(tool);
    h.restart();
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    let long = format!("{}é{}", "a".repeat(19), "b".repeat(30));
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", &long);
    calls(
        &mut h,
        work,
        driver::timed::RUN_TESTS,
        "{}",
        &format!("{}\n\n", "c".repeat(10)),
    );
    assert_eq!(
        versions(&h, work),
        [
            format!("Call 1, asked as {{}}. It gave:\n{}\n\n(cut: 19 of 51)", "a".repeat(19)),
            format!("Call 2, asked as {{}}. It gave:\n{}", "c".repeat(10)),
        ],
        "the first result is cut before the character the bound falls in, the second is whole with its trailing blanks left off"
    );
    let kept = h.d().work(work).expect("the work").work;
    assert!(
        kept.results.values().any(|r| **r == *long),
        "the whole result is kept in the work's records"
    );
}

/// A test that failed, as a result of `run_tests` says it, saying `said`, in the words of the repository's file.
fn failed_saying(tool: &flow::agents::Tool, name: &str, said: &str) -> String {
    let words = tool.result.as_ref().expect("run_tests says a result");
    let line = flow::agents::fill(&words.test, &[("name", name), ("became", &words.failed), ("time", "")]);
    format!(
        "{line}\n{}",
        flow::agents::fill(&words.output, &[("said", &flow::system::fenced(said))])
    )
}

// The version is the result as the engineer's round is given it: what each test that failed said is cut to the bytes
// the tool's words allow before the result is cut at its bound, so that a test that said a great deal does not take the
// room of the tests after it, and the version names the bytes the record holds where the result is still longer; the
// records keep the result whole.
#[test]
fn what_each_test_said_is_cut_in_the_version_as_in_a_round_and_the_records_keep_the_result_whole() {
    let tool = run_tests_tool();
    let words = tool.result.clone().expect("run_tests says a result");
    let mut h = H::with(vec![runs()]);
    h.tests_tool = Some(tool.clone());
    h.restart();
    let (_, work) = h.add_let_on(new_item("Greet", &[], "runs"));
    // Some 26,000 bytes: more than a test's words may take (`output_bytes`), and ten of them cut so more than the bound
    // of a result.
    let long = (0..2_000).map(|n| format!("state {n:06}\n")).collect::<String>();
    let long = long.trim_end();
    let one = [
        failed_saying(&tool, "tests::a", "a panicked"),
        failed_saying(&tool, "tests::b", long),
        failed_saying(&tool, "tests::c", "c panicked"),
    ]
    .join("\n");
    let many = (0..10)
        .map(|n| failed_saying(&tool, &format!("tests::t{n}"), long))
        .collect::<Vec<_>>()
        .join("\n");
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", &one);
    calls(&mut h, work, driver::timed::RUN_TESTS, "{}", &many);
    let shown = versions(&h, work);
    assert_eq!(shown.len(), 2);
    assert_eq!(
        shown[0],
        format!("Call 1, asked as {{}}. It gave:\n{}", words.given(&one)),
        "each test's words cut, and the result under its bound, so no cut at the bound"
    );
    assert!(
        shown[0].contains("a panicked")
            && shown[0].contains("c panicked")
            && shown[0].contains("bytes of what it said are left out]")
            && shown[0].len() < 3 * words.output_bytes + 400,
        "{} bytes",
        shown[0].len()
    );
    assert!(
        shown[1].ends_with(&format!("(cut: 20000 of {})", many.len())),
        "a result still longer than the bound is cut there, and says the bytes the record holds: {}",
        &shown[1][shown[1].len() - 60..]
    );
    let kept = h.d().work(work).expect("the work").work;
    assert!(
        kept.results.values().any(|r| **r == *one) && kept.results.values().any(|r| **r == *many),
        "the whole results are kept in the work's records"
    );
}
