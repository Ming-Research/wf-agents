//! A text of a work that cannot be read, where a round or an act of the real carriers needs it: that work is paused,
//! saying why, after the one failure, and another work goes on (decision `a-long-text-is-held-only-until-it-is-saved`).

use store::WorkNumber;
use work::TextKey;

use super::{Fake, On, Real, ended, item_text};

/// Adds two works and lets on the first, with the texts `picks` names of it lost, until it is paused, and then the
/// second until it has ended; the first is then still paused, for that text, after one failure. One at a time, so that
/// the first is the one given what the fake asks for once.
async fn the_first_is_paused(real: &mut Real, picks: fn(&TextKey, u64) -> bool, named: &str) -> WorkNumber {
    let first = real.add().await;
    let second = real.add().await;
    let of = first.0;
    real.lost.lose(move |key| picks(key, of));
    real.let_on(first);
    real.until(|real| real.paused(first)).await;
    real.let_on(second);
    real.until(|real| ended(&real.decision(second))).await;
    let records = real.work(first).records;
    let why = decide::pause(&records)
        .and_then(|pause| pause.why.clone())
        .expect("a reason");
    assert!(
        why.contains(named) && why.contains("cannot be read: the test lost it"),
        "{why:?}, of {:?} and {:?}",
        records.pauses,
        records.returned
    );
    let failed = records.returned.iter().filter(|r| r.failed.is_some()).count();
    assert_eq!(failed, 1, "{why}");
    first
}

// The review is given the version of `found` the plan wrote, which cannot be read: no program is started for it, and
// its work is paused. Fails where the round is given the version as empty or not at all, or is tried again.
#[tokio::test]
async fn a_round_given_a_version_that_cannot_be_read_pauses_its_work() {
    let fake = Fake {
        says_tests: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Entries, fake, None, "true");
    let lost =
        |key: &TextKey, of| matches!(key, TextKey::Version { work, block, .. } if *work == of && block.0 == "found");
    the_first_is_paused(&mut real, lost, "`found`").await;
    let reviews = real.calls().iter().filter(|call| call.of("Review")).count();
    assert_eq!(reviews, 1, "only the other work is reviewed");
}

// The review's second round is given the results of its calls of `item_text`, which cannot be read. Fails where the
// round is given without them, or with them empty.
#[tokio::test]
async fn a_round_given_a_result_that_cannot_be_read_pauses_its_work() {
    // Longer than the store holds in a result, so that the result is read from its row.
    let words = "x".repeat(2 * work::HELD_RESULT_BYTES);
    let (mut real, _) = item_text::asking(&words, &words);
    let lost = |key: &TextKey, of| matches!(key, TextKey::Result { work, .. } if *work == of);
    the_first_is_paused(&mut real, lost, "the result of call").await;
}

// The check reads what the work wrote of its code, which cannot be read: its work is paused. Fails where the act takes
// it for nothing written, or is tried again.
#[tokio::test]
async fn an_act_that_needs_a_text_that_cannot_be_read_pauses_its_work() {
    let mut real = Real::open(On::Acts, Fake::default(), None, "true");
    let lost =
        |key: &TextKey, of| matches!(key, TextKey::Version { work, block, .. } if *work == of && block.0 == "code");
    the_first_is_paused(&mut real, lost, "`code`").await;
}
