//! A block that holds what the CI found of the tests (`holds_test_results` of its file) as a round is given it: with
//! what each test said cut in the bytes the words of `run_tests` allow, while the work keeps it whole.

use service::Act;

use crate::{BIG_LINES, Fake, On, Real, ended, tests_said};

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
