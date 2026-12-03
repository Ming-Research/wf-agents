//! What a failed test says and the kind of its failure, read from the JUnit of a run: the shapes nextest and vitest
//! write, by the JUnit schema both follow (nextest's `flakyFailure` and `rerunFailure` are elements of that schema) and
//! by XML 1.0 (character data, CDATA sections, the end-of-line rule).

use super::super::results;
use super::fast::{job, named};
use super::*;

fn read(xml: &str) -> results::Run {
    results::read(&[("junit.xml".to_string(), xml.as_bytes().to_vec())]).unwrap()
}

// A section of character data in the failure and in the standard error is text like any other, so that the standard
// error is found whole inside the failure's words however each is written; `]]>` is written across two sections.
#[test]
fn a_failed_test_whose_text_is_in_character_data_sections_is_read_as_text() {
    let run = read(
        r#"<testsuites><testsuite name="u">
  <testcase name="a"><failure><![CDATA[x < y ]]]]><![CDATA[> z]]></failure><system-err><![CDATA[later & worse]]></system-err></testcase>
  <testcase name="b"><failure><![CDATA[boom <1>]]> and more</failure><system-err>boom &lt;1&gt;</system-err></testcase>
</testsuite></testsuites>"#,
    );
    let said: Vec<Option<&str>> = run.cases.iter().map(|c| c.said.as_deref()).collect();
    assert_eq!(said, [Some("x < y ]]> z\nlater & worse"), Some("boom <1> and more")]);
}

// Where a failed test has no words of its failure, its standard error is what it said, and its standard output only
// where there is no standard error. Where it has words, a blank standard error adds nothing and the standard output
// is not read. (Unchanged by the work: the old behaviour on both sides.)
#[test]
fn a_failed_test_says_its_standard_output_only_where_nothing_else_says_anything() {
    let run = read(
        r#"<testsuites><testsuite name="u">
  <testcase name="only_out"><failure/><system-out>out</system-out></testcase>
  <testcase name="blank_err"><failure/><system-err> 
</system-err><system-out>out</system-out></testcase>
  <testcase name="both"><failure/><system-err>err</system-err><system-out>out</system-out></testcase>
  <testcase name="words_and_blank_err"><failure>words</failure><system-err>
 </system-err><system-out>out</system-out></testcase>
  <testcase name="words_and_out"><failure>words</failure><system-out>out</system-out></testcase>
  <testcase name="nothing"><failure/><system-err/></testcase>
</testsuite></testsuites>"#,
    );
    let said: Vec<Option<&str>> = run.cases.iter().map(|c| c.said.as_deref()).collect();
    assert_eq!(
        said,
        [
            Some("out"),
            Some("out"),
            Some("err"),
            Some("words"),
            Some("words"),
            None
        ]
    );
}

// What nextest writes of a test that was retried: the failure is the final one, and the standard error of an earlier
// attempt is inside a `rerunFailure`, not the test's own; a test that passed on a retry is a pass with no words.
#[test]
fn what_an_earlier_attempt_wrote_is_not_what_the_failed_test_said() {
    let run = read(
        r#"<testsuites><testsuite name="u">
  <testcase name="failed"><failure type="test failure">last</failure><rerunFailure type="test failure"><system-err>first attempt</system-err></rerunFailure><system-err>last attempt</system-err></testcase>
  <testcase name="flaky"><flakyFailure type="test failure"><system-err>first attempt</system-err></flakyFailure><system-err>second</system-err></testcase>
</testsuite></testsuites>"#,
    );
    let got: Vec<(results::Outcome, Option<&str>, Option<&str>)> = run
        .cases
        .iter()
        .map(|c| (c.outcome, c.kind.as_deref(), c.said.as_deref()))
        .collect();
    assert_eq!(
        got,
        [
            (
                results::Outcome::Failed,
                Some("test failure"),
                Some("last\nlast attempt")
            ),
            (results::Outcome::Passed, None, None),
        ]
    );
}

// Where the failure's words and the standard error meet, one line break stands between them, whatever blank lines
// each has at that end, and the words keep what they begin with. An end of line written as CR LF is one line break
// (XML 1.0, 2.11), so a standard error that the words hold with CR LF is still found inside them.
#[test]
fn the_failure_and_the_standard_error_meet_in_one_line_break() {
    let run = read(
        "<testsuites><testsuite name=\"u\">\
         <testcase name=\"blank\"><failure>  words\n\n\n</failure><system-err>\n\n  err\n</system-err></testcase>\
         <testcase name=\"crlf\"><failure>a\r\nb\r\nc</failure><system-err>b\nc</system-err></testcase>\
         </testsuite></testsuites>",
    );
    let said: Vec<Option<&str>> = run.cases.iter().map(|c| c.said.as_deref()).collect();
    assert_eq!(said, [Some("  words\n  err\n"), Some("a\nb\nc")]);
}

// The failure's `type` decides no outcome: the element and its message do. A test the budget stopped is Stopped and
// keeps the kind its element says.
#[test]
fn the_kind_does_not_decide_the_outcome() {
    let run = read(
        r#"<testsuites><testsuite name="u">
  <testcase name="timeout"><failure type="test timeout">words</failure></testcase>
  <testcase name="budget"><error message="stopped: the fast check's time ran out" type="test timeout"/></testcase>
  <testcase name="skipped" ><skipped type="test timeout"/></testcase>
</testsuite></testsuites>"#,
    );
    let got: Vec<(results::Outcome, Option<&str>)> = run.cases.iter().map(|c| (c.outcome, c.kind.as_deref())).collect();
    assert_eq!(
        got,
        [
            (results::Outcome::Failed, Some("test timeout")),
            (results::Outcome::Stopped, Some("test timeout")),
            (results::Outcome::Skipped, None),
        ]
    );
}

// A test the fast run's budget stopped is said with the budget's word, not as a failure of a kind, even where its
// element carries a `type`; and a kind that looks like a place of the words is said as it is.
#[tokio::test]
async fn a_stopped_test_keeps_the_budgets_word_and_a_kind_is_said_as_it_is() {
    let hub = Hub::new();
    let head = hub.committed().await;
    let xml = r#"<testsuites><testsuite name="carry">
  <testcase name="tools::tests::a" time="1"><error message="stopped: the fast check's time ran out" type="test timeout"/></testcase>
  <testcase name="tools::tests::b" time="0.3"><failure message="m" type="{name} {time} {kind}">w</failure></testcase>
</testsuite></testsuites>"#;
    hub.github().fast(
        &head,
        vec![job("test", Outcome::Failed("failure".into()), 5)],
        Some(("test-results", vec![("test.xml".to_string(), xml.as_bytes().to_vec())])),
    );
    let asked = named(&["tools::tests::a", "tools::tests::b"], &[]);
    let result = hub.named_check(&asked).await.unwrap().expect("nothing stopped it");
    let words = tool().result.expect("the tool has result words");
    assert!(
        result.contains(&format!("- tools::tests::a: {}", words.stopped)),
        "{result}"
    );
    assert!(!result.contains("tools::tests::a: failed"), "{result}");
    assert!(
        result.contains("- tools::tests::b: failed ({name} {time} {kind}) in 0.3 s\n"),
        "{result}"
    );
}
