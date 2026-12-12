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
    let commits: Vec<String> = ["c1", "c2", "c3", "c4"].map(String::from).to_vec();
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
        &commits,
        "m",
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!(judged(&host), ["c4", "c2", "c3"]);
    assert_eq!(host.askings(), [asking; 3]);
    assert_eq!(found.red, Some((2, failing("the third fails"))));
    assert_eq!((found.last, found.steps), (failing("the last fails"), 2));
    // A lot that passes judges its last commit alone.
    let host = Fake::new("m").judges(Ok(Some(Verdict::default())));
    let found = lot_verdict(
        &host,
        &last(&place),
        &commits,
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
        &commits,
        "m",
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!((found.last, found.red, found.steps), (held, None, 1));
}
