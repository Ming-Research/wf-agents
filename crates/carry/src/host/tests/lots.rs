//! The verdict on a lot's commits: the last judged in full, and, where it fails by the lot's own change, the first that
//! fails found by halving the commits before it.

use std::sync::Arc;

use super::fake::{Asked, Fake};
use super::*;
use crate::git::Place;

// For every lot of up to eight commits and every place of the first that fails, the halving finds that place, judging
// no commit twice and never the last, in no more steps than the number of commits halves to one, rounded up. Fails where
// the search misses the first that fails, judges a commit again, or takes a step more than the bound.
#[test]
fn the_halving_finds_the_first_commit_that_fails_within_the_bound_for_every_lot_of_up_to_eight() {
    for n in 1..=8usize {
        let bound = n.next_power_of_two().trailing_zeros();
        for first in 0..n {
            let mut halving = Halving::of(n);
            let mut judged = Vec::new();
            while let Some(at) = halving.next() {
                assert!(
                    at < n - 1 && !judged.contains(&at),
                    "{n}, {first}: {at} after {judged:?}"
                );
                judged.push(at);
                halving.judged(at, at >= first);
            }
            let (found, steps) = halving.found();
            assert_eq!(found, first, "a lot of {n} whose first failing commit is {first}");
            assert_eq!(steps as usize, judged.len());
            assert!(steps <= bound, "a lot of {n}: {steps} steps, over {bound}");
        }
    }
}

/// The branch of the lot's last work, as the host is given it.
fn last(place: &Place) -> Branch<'_> {
    Branch {
        work: WorkNumber(4),
        item: ItemNumber(4),
        title: "The fourth",
        about: "",
        place,
        continues: None,
    }
}

fn failing(why: &str) -> Verdict {
    Verdict {
        failed: Some(why.to_string()),
        ..Verdict::default()
    }
}

fn entries() -> Vec<LotEntry> {
    (1..=4)
        .map(|n| LotEntry {
            work: n,
            item: n,
            head: format!("h{n}"),
            commit: format!("c{n}"),
        })
        .collect()
}

/// The commits judged, in order.
fn judged(host: &Fake) -> Vec<String> {
    (host.asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Verdict(commit) => Some(commit),
            _ => None,
        })
        .collect()
}

// A lot of four whose last commit fails, its third the first to fail: the last is judged, then the second, which
// passes, then the third, which fails, each as the last work's round asks; the third is named, with the verdict on it.
// A lot whose last passes judges nothing more, and one whose commit before the last is judged held is held. Fails where
// a commit is judged that the halving does not need, or the verdict named is another commit's.
#[tokio::test]
async fn a_lot_whose_last_commit_fails_is_halved_to_the_first_that_fails_as_its_last_work_asks() {
    let entries = entries();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let asking = Asking::Round(RunId(9), 1);
    let host = Arc::new(
        Fake::new("m")
            .judges(Ok(Some(failing("the last fails"))))
            .judges(Ok(Some(Verdict::default())))
            .judges(Ok(Some(failing("the third fails")))),
    );
    let found = lot_verdict(
        &host,
        &last(&place),
        &entries,
        "m",
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!(judged(&host), ["c4", "c2", "c3"]);
    assert_eq!(
        host.manifests(),
        [
            ("m".to_string(), entries.clone()),
            ("m".to_string(), entries[..2].to_vec()),
            ("m".to_string(), entries[..3].to_vec()),
        ]
    );
    assert_eq!(host.askings(), [asking; 3]);
    assert_eq!(found.red, Some((2, failing("the third fails"))));
    assert_eq!((found.last, found.steps), (failing("the last fails"), 2));
    // A lot that passes judges its last commit alone.
    let host = Fake::new("m").judges(Ok(Some(Verdict::default())));
    let found = lot_verdict(
        &host,
        &last(&place),
        &entries,
        "m",
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!(judged(&host), ["c4"]);
    assert_eq!((found.red, found.steps), (None, 0));
    // A commit before the last that is held holds the lot.
    let held = Verdict {
        held: Some("fails on main too".to_string()),
        ..Verdict::default()
    };
    let host = Fake::new("m")
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(held.clone())));
    let found = lot_verdict(
        &host,
        &last(&place),
        &entries,
        "m",
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!((found.last, found.red, found.steps), (held, None, 1));
}

// Each commit before the last is judged on the part of the check that failed the last, as its verdict names it: tests
// and checks run by name, or full workflows, are asked for as they were named, and the whole check where the last failed
// by the whole. The commit found is given the verdict on it of that part. Fails where a step is judged whole though the
// last named a part, or on another part than the last's.
#[tokio::test]
async fn each_step_of_a_search_is_judged_on_the_part_that_failed_the_last_commit() {
    let entries = entries();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let asking = Asking::Round(RunId(9), 1);
    let named = Part::Named {
        tests: vec!["tools::tests::b".to_string()],
        checks: vec!["lint".to_string()],
        new_tests: Vec::new(),
    };
    let workflows = Part::Workflows(vec!["gate.yml".to_string()]);
    for part in [named, workflows, Part::Whole] {
        let fails_last = Verdict {
            part: Some(part.clone()),
            ..failing("the last fails")
        };
        let third = Verdict {
            part: Some(part.clone()),
            ..failing("the third fails")
        };
        let host = Fake::new("m")
            .judges(Ok(Some(fails_last)))
            .judges(Ok(Some(Verdict::default())))
            .judges(Ok(Some(third.clone())));
        let found = lot_verdict(
            &host,
            &last(&place),
            &entries,
            "m",
            (asking, &Mutex::new(())),
            &mut Stop::never(),
        )
        .await
        .expect("the host judges")
        .expect("not stopped");
        let step = |commit: &str| match &part {
            Part::Whole => Asked::Verdict(commit.to_string()),
            part => Asked::Part(commit.to_string(), part.clone()),
        };
        let asked: Vec<Asked> = (host.asked().into_iter())
            .filter(|asked| matches!(asked, Asked::Verdict(_) | Asked::Part(..)))
            .collect();
        assert_eq!(
            asked,
            [Asked::Verdict("c4".to_string()), step("c2"), step("c3")],
            "{part:?}"
        );
        assert_eq!((found.red, found.steps), (Some((2, third)), 2), "{part:?}");
    }
}

// A host shared by `Arc`, as the acts and the tools share it, gives the whole check on a lot's last commit to the host's
// own `verdict`, not only to its `judge`: a host that makes a record of the whole check (GitHub's does) overrides it. Fails
// where the shared host forwards `judge` alone, so that the host's `verdict` is never asked.
#[tokio::test]
async fn a_shared_host_is_asked_for_the_verdict_by_the_whole_check_through_its_own_verdict() {
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let host = Arc::new(Fake::new("m").judges(Ok(Some(Verdict::default()))));
    lot_verdict(
        &host,
        &last(&place),
        &entries(),
        "m",
        (Asking::Round(RunId(9), 1), &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!(host.whole_verdicts(), 1);
    assert_eq!(judged(&host), ["c4"]);
}
