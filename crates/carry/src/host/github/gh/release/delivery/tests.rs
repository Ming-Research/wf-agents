//! The batches of a step against a place held in memory, which answers a push as `git push --porcelain` does.

use std::collections::BTreeSet;

use super::*;

/// The names of this many references, `refs/kept/a/heads/work-000-a` onwards.
fn names(count: usize) -> Vec<String> {
    (0..count).map(|n| format!("refs/kept/a/heads/work-{n:03}-a")).collect()
}

/// What came of a step that pushes `count` references to a place that refuses every reference of a push where `refuse`
/// holds for the names the push gives, as a hook before it receives does: how the step ended, the names the place
/// holds, and how many pushes it was given.
fn step(count: usize, refuse: impl Fn(&[&str]) -> bool) -> (Result<(), String>, Vec<String>, usize) {
    let wanted = names(count)
        .into_iter()
        .map(|to| Spec {
            commit: "c".to_string(),
            to,
        })
        .collect();
    let mut delivery = Delivery::new("refs/kept/a".to_string(), wanted);
    let (mut holds, mut pushes) = (BTreeSet::new(), 0);
    while let Some(batch) = delivery.next() {
        pushes += 1;
        let given: Vec<&str> = batch.iter().map(|spec| spec.to.as_str()).collect();
        let refused = refuse(&given);
        let flag = if refused { "!" } else { "*" };
        let out = (batch.iter())
            .map(|spec| format!("{flag}\t{}:{}\t[remote rejected]\n", spec.commit, spec.to))
            .collect();
        if !refused {
            holds.extend(given.iter().map(|name| name.to_string()));
        }
        let said = git::Said {
            ok: !refused,
            code: None,
            out,
            err: if refused { "refused".to_string() } else { String::new() },
        };
        delivery.settle(&batch, said);
    }
    (delivery.ended(), holds.into_iter().collect(), pushes)
}

// More references than the place takes in one push all arrive, in pushes of at most fifty, and a step with nothing to
// keep makes no push. Fails where every reference goes in one push.
#[test]
fn more_references_than_one_push_takes_all_arrive_in_batches() {
    let (ended, holds, pushes) = step(120, |given| given.len() > 50);
    ended.expect("all arrive");
    assert_eq!(holds, names(120));
    assert_eq!(pushes, 3);
    let (ended, _, pushes) = step(0, |_| false);
    ended.expect("nothing to keep");
    assert_eq!(pushes, 0);
}

// A batch the place refuses is halved until it takes it, and the step does not fail where all arrive in the end. Fails
// where a refused batch is given up, or a refusal that was mended is still said.
#[test]
fn a_refused_batch_is_halved_until_all_arrive() {
    let (ended, holds, _) = step(60, |given| given.len() > 10);
    ended.expect("all arrive");
    assert_eq!(holds, names(60));
}

// What the place will not take keeps nothing else from being kept in the same step: the two oldest batches, or one
// reference in each of them. Fails where the step stops at the oldest refused pushes, or gives up a batch for one
// reference of it.
#[test]
fn what_is_refused_at_the_front_keeps_nothing_else_from_being_kept() {
    let (ended, holds, _) = step(120, |given| given.iter().any(|name| name.contains("/work-0")));
    ended.expect_err("the oldest hundred are refused");
    assert_eq!(holds, names(120)[100..]);

    let refused = |name: &str| name.contains("/work-010-") || name.contains("/work-060-");
    let (ended, holds, _) = step(120, |given| given.iter().any(|name| refused(name)));
    let why = ended.expect_err("two are refused");
    assert!(why.contains("work-010-a") && why.contains("work-060-a"), "{why}");
    let mut all = names(120);
    all.retain(|name| !refused(name));
    assert_eq!(holds, all);
}

// A place that takes nothing is given sixteen pushes of a project in a step. Fails where the step goes on halving.
#[test]
fn a_place_that_takes_nothing_gets_a_bounded_number_of_pushes() {
    let (ended, holds, pushes) = step(120, |_| true);
    let why = ended.expect_err("nothing is taken");
    assert!(why.starts_with("given up after 16 pushes"), "{why}");
    assert!(holds.is_empty());
    assert_eq!(pushes, 16);
}
