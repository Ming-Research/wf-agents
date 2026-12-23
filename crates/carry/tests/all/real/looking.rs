//! The look at whether the work merges, an act of the engine's, as the real carrier runs it between the build and the
//! check: a branch that merges ends its round and writes nothing, and one main moved into a conflict with is told in the
//! block the look writes.

use decide::{BlockId, Writer};
use store::WorkNumber;

use crate::real::{Fake, On, Real, ended};

/// Each version of the block the look writes, as its content, with whether a run wrote it.
fn found(real: &Real, work: WorkNumber) -> Vec<(String, bool)> {
    let kept = real.work(work);
    let block = BlockId::from("mergeable_found");
    let versions = decide::versions(&kept.records).remove(&block).unwrap_or_default();
    (versions.into_iter())
        .map(|v| {
            (
                kept.contents[&(block.clone(), v.at)]
                    .read()
                    .expect("the text is held")
                    .to_string(),
                matches!(v.by, Writer::Run(_)),
            )
        })
        .collect()
}

#[tokio::test]
async fn a_look_at_a_branch_that_merges_ends_its_round_and_writes_nothing() {
    let mut real = Real::open(On::Looking, Fake::default(), None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| ended(&real.decision(work))).await;
    // Each run of the look ended with its round, and it ran again where what it watches was new to it after the check.
    let finished = real.finished(work);
    assert!(finished.iter().any(|cell| cell == "look"), "the look ran: {finished:?}");
    let others: Vec<&String> = finished.iter().filter(|cell| *cell != "look").collect();
    assert_eq!(others, ["start", "build", "check", "merge"]);
    assert_eq!(found(&real, work), Vec::<(String, bool)>::new());
}

#[tokio::test]
async fn a_look_at_a_branch_main_moved_into_a_conflict_with_writes_what_it_found() {
    let fake = Fake {
        moves_main_into_a_conflict: true,
        ..Fake::default()
    };
    let mut real = Real::open(On::Looking, fake, None, "true");
    let work = real.add().await;
    real.let_on(work);
    real.until(|real| !found(real, work).is_empty()).await;
    let found = found(&real, work);
    let (said, by_a_run) = &found[0];
    assert!(by_a_run, "the look's run wrote it");
    assert!(
        said.starts_with("The branch does not merge into main at ") && said.contains("built.txt"),
        "{said}"
    );
}
