//! A block that holds what the CI found of the tests (`holds_test_results` of its file) as a round is given it: with
//! what each test said cut in the bytes the words of `run_tests` allow, while the work keeps it whole; and a version cut
//! as a round is given it, which names the version the tool `version` gives whole.

use service::Act;

use crate::real::{BIG_LINES, Fake, LONG_LINES, On, Real, ended, long_said, tests_said};

// The plan writes what the CI found of two tests, one of which said two thousand seven hundred lines; the review, which
// reads it, is given the test that said much as its beginning and its end with what was left out said, and the other
// test whole. The work keeps what the plan wrote as it wrote it, and the line after the fence, though no bound of the
// version cut it, says how many bytes the records hold and the number of the version, by which the tool `version`
// gives the whole that holds what the cut of the test left out. The one test of the wiring of what a round is given of
// such a block, through a real carrier and a fake command line, and of its number being that of the version the work
// keeps whole.
#[tokio::test]
async fn a_reader_of_a_block_that_holds_test_results_is_given_what_each_test_said_cut_and_told_where_the_whole_is() {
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
    assert!(
        whole.len() > 25_000 && whole.len() < 40_000,
        "the version is long, and shorter than the bound of a version: {} bytes",
        whole.len()
    );
    let (number, line) = number_named(&review.stdin, "found");
    // The line says how many bytes the records hold, and that of them the bytes the marker in the fence says it left
    // out are not in the message: no other bytes, such as the marker's own.
    let marker = (review.stdin.lines())
        .find(|l| l.starts_with('[') && l.ends_with(" bytes of what it said are left out]"))
        .expect("the fence holds the marker of the cut");
    let bytes =
        (marker.split_once(", ").and_then(|(_, rest)| rest.split(' ').next())).expect("the marker says the bytes");
    assert!(
        line.starts_with(&format!("({bytes} of the {} bytes of `found`", whole.len())),
        "the line says what the marker says, and how many bytes the records hold: {line}"
    );
    let left_out = first_line_left_out(&review.stdin, " bytes of what it said are left out]");
    assert!(
        !review.stdin.contains(&left_out),
        "the first line left out is not given: {left_out}"
    );
    assert_eq!(
        whole_numbered(&kept.records, &kept.contents, "found", number),
        Some(&whole),
        "the version the number names is the one the work keeps whole"
    );
    assert!(
        whole.contains(&left_out),
        "the whole holds what the cut left out: {left_out}"
    );
}

/// The number of the version of `block` that the message `stdin` names in the line that says what was left out of it,
/// which says that the tool `version` gives it whole, and the line.
fn number_named(stdin: &str, block: &str) -> (u64, String) {
    let words = format!("`{block}`, version ");
    let line = (stdin.lines())
        .find(|l| l.contains("are left out above") && l.contains(&words))
        .unwrap_or_else(|| panic!("the message says what it left out of `{block}`:\n{stdin}"));
    assert!(
        line.ends_with("The tool `version` gives it whole.)"),
        "the line says how to read the whole: {line}"
    );
    let at = line.find(&words).expect("the line names the version");
    let number = (line[at + words.len()..].chars())
        .take_while(char::is_ascii_digit)
        .collect::<String>()
        .parse()
        .expect("the version is a number");
    (number, line.to_string())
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

/// The content the work keeps of the version of `block` that `number` names, as the tool `version` finds it among the
/// block's versions.
fn whole_numbered<'a>(
    records: &decide::Records,
    contents: &'a std::collections::BTreeMap<(decide::BlockId, decide::Seq), String>,
    block: &str,
    number: u64,
) -> Option<&'a String> {
    let block = decide::BlockId::from(block);
    let at = records.place([&block], number)?;
    contents.get(&(block, at))
}

// A version longer than a round is given of one is given as its beginning and its end, and a line after it names the
// version, which the tool `version` gives whole. The one test that the number the message names, through a real
// carrier, is that of the version the work keeps whole, which holds what the message left out.
#[tokio::test]
async fn the_number_a_cut_version_names_is_that_of_the_version_the_work_keeps_whole() {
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
    let (number, _) = number_named(&review.stdin, "long");
    let left_out = first_line_left_out(&review.stdin, " bytes left out]");
    assert!(
        review.stdin.contains("line 00000") && review.stdin.contains(&format!("line {:05}", LONG_LINES - 1)),
        "the beginning and the end of the version are given"
    );
    assert!(
        !review.stdin.contains(&left_out),
        "the first line left out is not given: {left_out}"
    );
    let kept = real.work(work);
    let whole = long_said();
    assert_eq!(
        whole_numbered(&kept.records, &kept.contents, "long", number),
        Some(&whole),
        "the version the number names is the one the work keeps whole"
    );
    assert!(
        whole.contains(&left_out),
        "the whole holds what the message left out: {left_out}"
    );
}
