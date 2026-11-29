//! A block that holds what the CI found of the tests (`holds_test_results` of its file) as a round is given it: with
//! what each test said cut in the bytes the words of `run_tests` allow, while the work keeps it whole; and a version cut
//! as a round is given it, which says where the store keeps the whole.

use std::sync::Arc;

use serde_json::{Value, json};
use service::Act;

use crate::{BIG_LINES, Fake, LONG_LINES, On, Real, beside, ended, long_said, tests_said};

// The plan writes what the CI found of two tests, one of which said six hundred lines; the review, which reads it, is
// given the test that said much as its beginning and its end with what was left out said, and the other test whole,
// and the work keeps what the plan wrote as it wrote it. The one test of the wiring of what a round is given of such a
// block, through a real carrier and a fake command line.
#[tokio::test]
async fn a_reader_of_a_block_that_holds_test_results_is_given_what_each_test_said_cut_and_the_work_keeps_it_whole() {
    let fake = Fake {
        says_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Entries, fake, None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    let kept = real.work(work);
    let block = decide::BlockId::from("found");
    let versions = decide::versions(&kept.records).remove(&block).unwrap_or_default();
    let whole = tests_said();
    let written: Vec<&str> = (versions.iter())
        .map(|v| kept.contents[&(block.clone(), v.at)].as_str())
        .collect();
    assert_eq!(written, [whole.as_str()], "the work keeps what the plan wrote, whole");
    let calls = real.calls();
    let review = (calls.iter()).find(|c| c.of("Review")).expect("the review ran");
    let first = "state 0000\n";
    let last = format!("\nstate {:04}\n```", BIG_LINES - 1);
    assert!(
        review.stdin.contains(first) && review.stdin.contains(&last),
        "the beginning and the end of what the big test said are given:\n{}",
        review.stdin
    );
    assert!(
        review.stdin.contains(" lines, ") && review.stdin.contains(" bytes of what it said are left out]"),
        "what was left out is said:\n{}",
        review.stdin
    );
    assert!(
        !review.stdin.contains("state 0300"),
        "the middle of what it said is not given:\n{}",
        review.stdin
    );
    assert!(
        review
            .stdin
            .contains("- tests::small: failed\n  What it said:\n```\nsmall panicked\n```"),
        "the other test is given whole:\n{}",
        review.stdin
    );
}

/// The place of the version of `block` that the message `stdin` names as the one the records hold whole, from the line
/// that says what was left out of it.
fn place_named(stdin: &str, block: &str) -> (u64, String) {
    let words = "The whole is in this work's records as version ";
    let line = (stdin.lines())
        .find(|l| l.contains("are left out above") && l.contains(&format!("`{block}`")))
        .unwrap_or_else(|| panic!("the message says what it left out of `{block}`:\n{stdin}"));
    let at = line
        .find(words)
        .unwrap_or_else(|| panic!("the line names the place: {line}"));
    let place = (line[at + words.len()..].chars())
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("the place is a number");
    (place, line.to_string())
}

/// The first line the message `stdin` left out of a version given as its beginning and its end, as it is the line that
/// follows the last given before the mark that says what was left out, each line being a word, a space and a number.
fn first_line_left_out(stdin: &str, mark: &str) -> String {
    let lines: Vec<&str> = stdin.lines().collect();
    let at = (lines.iter())
        .position(|l| l.starts_with('[') && l.ends_with(mark))
        .unwrap_or_else(|| panic!("the version is given with what was left out said:\n{stdin}"));
    let last_given = lines[at - 1];
    let (word, n) = last_given
        .rsplit_once(' ')
        .unwrap_or_else(|| panic!("the line before the mark is a line of the version: {last_given}"));
    let next: u64 = n.parse::<u64>().expect("a number ends the line") + 1;
    format!("{word} {next:0width$}", width = n.len())
}

/// What `query`, on the store the work is kept in, reads of the version of `block` at `place`: its size, and ten bytes
/// from where `part` begins in it.
fn read_in_the_store(real: &Real, work: store::WorkNumber, block: &str, place: u64, part: &str) -> Value {
    let tool = beside()
        .tools
        .remove("query")
        .expect("query is a tool of the flow's files");
    let querying = carry::Querying::new(carry::Limits::FIXED, Some(&tool), &real.data, store::SCHEMA);
    let sql = format!(
        "SELECT length(content) AS size, substr(content, instr(content, '{part}'), 10) AS part FROM contents \
         WHERE work = {} AND block = '{block}' AND version = {place}",
        work.0
    );
    let answer = querying.answer(&json!({ "sql": sql }).to_string(), &Arc::new(carry::Cancel::default()));
    let answer: Value = serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{e}: {answer}"));
    answer["rows"].clone()
}

// A version longer than a round is given of one and no longer than `query` reads is given as its beginning and its end,
// and a line after it says the place of the whole in the records. The place is the version the store keeps the whole
// under (`contents.version`), and `query`, on the store the work is kept in, reads by `substr` what the message left
// out. The one test that the number the message names is the number of a row of the real store, and of the row that
// holds what was left out.
#[tokio::test]
async fn the_place_a_cut_version_names_is_where_the_store_keeps_it_and_query_reads_what_was_left_out_there() {
    let fake = Fake {
        says_long: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Entries, fake, None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    let review = (calls.iter()).find(|c| c.of("Review")).expect("the review ran");
    let (place, _) = place_named(&review.stdin, "long");
    let left_out = first_line_left_out(&review.stdin, " bytes left out]");
    assert!(
        review.stdin.contains("line 00000") && review.stdin.contains(&format!("line {:05}", LONG_LINES - 1)),
        "the beginning and the end of the version are given"
    );
    assert!(
        !review.stdin.contains(&left_out),
        "the first line left out is not given: {left_out}"
    );
    assert_eq!(
        read_in_the_store(&real, work, "long", place, &left_out),
        json!([{ "size": long_said().len(), "part": left_out }]),
        "the row the place names holds the whole version, and `substr` reads what the message left out of it"
    );
}

// A block that holds test results, of which one test said more than a round is given of one, is given as the version
// with that test cut and no longer than the bound of a version. The line after it says, all the same, where the records
// hold the whole, which is what each test said whole; and `query` reads there what the cut left out. The one test of
// that line and place for a version that no bound of the version cut.
#[tokio::test]
async fn a_check_with_a_test_cut_says_where_the_store_keeps_it_whole_and_query_reads_what_the_cut_left_out_there() {
    let fake = Fake {
        says_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Entries, fake, None, "true");
    let work = real.add().await;
    real.act(work, Act::Resume);
    real.until(|real| ended(&real.decision(work))).await;
    let calls = real.calls();
    let review = (calls.iter()).find(|c| c.of("Review")).expect("the review ran");
    let whole = tests_said();
    assert!(
        whole.len() > 25_000 && whole.len() < 40_000,
        "the version is long, and shorter than the bound of a version: {} bytes",
        whole.len()
    );
    let (place, line) = place_named(&review.stdin, "found");
    assert!(
        line.contains(&format!("of the {} bytes of `found`", whole.len())),
        "the line says how many bytes the records hold: {line}"
    );
    let left_out = first_line_left_out(&review.stdin, " bytes of what it said are left out]");
    assert!(
        !review.stdin.contains(&left_out),
        "the first line left out is not given: {left_out}"
    );
    assert_eq!(
        read_in_the_store(&real, work, "found", place, &left_out),
        json!([{ "size": whole.len(), "part": left_out }]),
        "the row the place names holds what each test said whole, and `substr` reads what the cut left out of it"
    );
}
