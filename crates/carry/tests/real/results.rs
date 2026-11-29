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
    let said: Vec<&str> = review
        .stdin
        .lines()
        .filter(|l| l.contains("are left out above"))
        .collect();
    let words = "The whole is in this work's records as version ";
    let line = (said.iter())
        .find(|l| l.contains("`long`"))
        .unwrap_or_else(|| panic!("the message says what it left out of `long`: {said:?}"));
    let at = line
        .find(words)
        .unwrap_or_else(|| panic!("the line names the place: {line}"));
    let place: u64 = (line[at + words.len()..].chars())
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("the place is a number");
    // What the message leaves out is between the line before the mark `inside` says and the line after it: the first
    // line left out is the one that follows the last line given before the mark.
    let lines: Vec<&str> = review.stdin.lines().collect();
    let mark = (lines.iter())
        .position(|l| l.starts_with('[') && l.ends_with(" bytes left out]"))
        .unwrap_or_else(|| panic!("the version is given with what was left out said: {said:?}"));
    let last_given = lines[mark - 1];
    let n: usize = last_given
        .strip_prefix("line ")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("the line before the mark is a line of the version: {last_given}"));
    let left_out = format!("line {:05}", n + 1);
    assert!(
        review.stdin.contains("line 00000") && review.stdin.contains(&format!("line {:05}", LONG_LINES - 1)),
        "the beginning and the end of the version are given"
    );
    assert!(
        !review.stdin.contains(&left_out),
        "the first line left out is not given: {left_out}"
    );
    let tool = beside()
        .tools
        .remove("query")
        .expect("query is a tool of the flow's files");
    let querying = carry::Querying::new(carry::Limits::FIXED, Some(&tool), &real.data, store::SCHEMA);
    let sql = format!(
        "SELECT length(content) AS size, substr(content, instr(content, '{left_out}'), 10) AS part FROM contents \
         WHERE work = {} AND block = 'long' AND version = {place}",
        work.0
    );
    let answer = querying.answer(&json!({ "sql": sql }).to_string(), &Arc::new(carry::Cancel::default()));
    let answer: Value = serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{e}: {answer}"));
    assert_eq!(
        answer["rows"],
        json!([{ "size": long_said().len(), "part": left_out }]),
        "the row the place names holds the whole version, and `substr` reads what the message left out of it: {answer}"
    );
}
