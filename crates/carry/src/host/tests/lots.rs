//! The verdict on a lot's commits: the last judged in full, and, where it fails by the lot's own change, the first that
//! fails found by halving the commits before it.

use std::sync::Arc;

use tokio::sync::Notify;

use super::fake::{Asked, Fake};
use super::*;
use crate::git::Place;

// The search finds the first commit that fails in every lot of up to eight: one at a time, in as many judgments as the
// number of commits halves to one, rounded up, and together, in one round that judges every commit before the last.
// Fails where the search stops elsewhere, judges a commit twice or the last, or takes more judgments or rounds.
#[test]
fn the_search_finds_the_first_commit_that_fails_within_the_bound_for_every_lot_of_up_to_eight() {
    for together in [false, true] {
        for n in 1..=8usize {
            let bound = n.next_power_of_two().trailing_zeros() as usize;
            for first in 0..n {
                let said = format!("a lot of {n} whose first failing commit is {first}, {together}");
                let mut search = Search::of(n);
                let mut judged = Vec::new();
                let mut rounds = 0;
                loop {
                    let places = search.next(together);
                    if places.is_empty() {
                        break;
                    }
                    rounds += 1;
                    let came: Vec<_> = (places.iter())
                        .map(|&at| {
                            assert!(at < n - 1 && !judged.contains(&at), "{said}: {at}");
                            judged.push(at);
                            let came = if at >= first { Came::Failed } else { Came::Passed };
                            (at, came)
                        })
                        .collect();
                    assert_eq!(search.judged(&came), None, "{said}");
                }
                assert_eq!(search.found(), first, "{said}");
                assert_eq!(search.steps() as usize, judged.len(), "{said}");
                if together {
                    assert_eq!((rounds, judged.len()), (usize::from(n > 1), n - 1), "{said}");
                } else {
                    assert!(judged.len() <= bound, "{said}: {judged:?}, over {bound}");
                }
            }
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
        batch: false,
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

// The whole check of a lot's last commit says it failed before the search for the work that fails it, which a check
// that follows a run reads; one that passes says nothing. Fails where it is not said of a failure, or is of a pass.
#[tokio::test]
async fn a_failed_last_commit_of_a_lot_is_said_before_the_search() {
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    for (last_verdict, said) in [(failing("the last fails"), true), (Verdict::default(), false)] {
        let host = Fake::new("m")
            .judges(Ok(Some(last_verdict)))
            .judges(Ok(Some(Verdict::default())))
            .judges(Ok(Some(Verdict::default())));
        let failed = Arc::<std::sync::atomic::AtomicBool>::default();
        let mut stop = Stop::never();
        stop.tells_failed(failed.clone());
        let asking = (Asking::Round(RunId(9), 1), &Mutex::new(()));
        let found = lot_verdict(&host, &last(&place), &entries(), "m", asking, &mut stop).await;
        found.expect("the host judges").expect("not stopped");
        assert_eq!(failed.load(std::sync::atomic::Ordering::SeqCst), said);
    }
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
        assert_eq!(found.before, Some(Verdict::default()), "the second commit's: {part:?}");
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

/// The verdict on the lot of four on this host, asked for as the last work's round does; fails the test where it does not
/// come within five seconds, as where the host waits for judgments that are never asked for.
async fn found_on(host: &Fake) -> Result<Option<LotVerdict>, Failed> {
    let entries = entries();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let repository = Mutex::new(());
    let branch = last(&place);
    let mut stop = Stop::never();
    let asking = (Asking::Round(RunId(9), 1), &repository);
    let found = lot_verdict(host, &branch, &entries, "m", asking, &mut stop);
    tokio::time::timeout(std::time::Duration::from_secs(5), found)
        .await
        .expect("the search ends")
}

fn held() -> Verdict {
    Verdict {
        held: Some("fails on main too".to_string()),
        ..Verdict::default()
    }
}

fn passing() -> Verdict {
    Verdict::default()
}

/// A host that judges together, giving the lot's last commit a failure and the three before it these.
fn judging(before: [Verdict; 3]) -> Fake {
    let host = Fake::new("m")
        .together()
        .judges_commit("c4", Ok(Some(failing("the last fails"))));
    (before.into_iter().enumerate()).fold(host, |host, (at, verdict)| {
        host.judges_commit(&format!("c{}", at + 1), Ok(Some(verdict)))
    })
}

// On a host that judges together, the three commits before a failing last are all asked for before the verdict on any of
// them is in, each with the works through it, and the first that fails is named. Fails where the search waits for one
// judgment before it asks for the next.
#[tokio::test]
async fn a_host_that_judges_together_is_asked_for_every_earlier_commit_at_once() {
    let host = judging([passing(), failing("the second fails"), failing("the third fails")]).meeting("c4", 3);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!(judged(&host), ["c4", "c1", "c2", "c3"]);
    let entries = entries();
    let through = |n: usize| ("m".to_string(), entries[..n].to_vec());
    assert_eq!(host.manifests()[1..], [through(1), through(2), through(3)]);
    assert_eq!(found.red, Some((1, failing("the second fails"))));
    assert_eq!(found.steps, 3);
}

// Where results contradict one another, a commit that passes clears those before it: the work sent back is that of the
// first commit failing after the last that passes, or the last where none does; halving, which judges c2 first, sends
// back the same work where c2 passes. Fails where a failure below a pass is blamed.
#[tokio::test]
async fn a_commit_that_passes_clears_the_failures_before_it() {
    let red = || failing("fails");
    for (before, sent_back) in [
        ([red(), passing(), red()], 2),
        ([red(), passing(), passing()], 3),
        ([passing(), red(), passing()], 3),
        ([red(), red(), passing()], 3),
        ([red(), red(), red()], 0),
        ([passing(), passing(), passing()], 3),
    ] {
        let said = format!("{before:?}");
        let found = found_on(&judging(before)).await.expect("judged").expect("not stopped");
        assert_eq!(found.red.map(|(at, _)| at), Some(sent_back), "{said}");
    }
    for (before, sent_back) in [([red(), passing(), red()], 2), ([red(), passing(), passing()], 3)] {
        let said = format!("one at a time, {before:?}");
        let mut host = judging(before);
        host.together = false;
        let found = found_on(&host).await.expect("judged").expect("not stopped");
        assert_eq!(found.red.map(|(at, _)| at), Some(sent_back), "{said}");
    }
}

// A commit held after the last that passes and before the first that fails after it holds the lot; one held below a pass
// or above that failure does not. Fails where the lot is held by a verdict the search has no need of, or sends a work
// back though the commit that would tell is held.
#[tokio::test]
async fn only_a_held_commit_between_the_passes_and_the_first_failure_holds_the_lot() {
    let red = || failing("fails");
    let found = found_on(&judging([passing(), held(), red()]))
        .await
        .expect("judged")
        .expect("not stopped");
    assert_eq!((found.last, found.red), (held(), None));
    for (before, sent_back) in [([held(), passing(), red()], 2), ([red(), held(), red()], 0)] {
        let said = format!("{before:?}");
        let found = found_on(&judging(before)).await.expect("judged").expect("not stopped");
        assert_eq!(found.red.map(|(at, _)| at), Some(sent_back), "{said}");
    }
}

/// A step that does not end while a test runs.
const NEVER: u64 = 86_400_000;

// The first commit fails while the steps of the two after it go on: it is named at once, and both are told to stop.
// Fails where the search waits for a step whose verdict it has no need of.
#[tokio::test(start_paused = true)]
async fn a_first_commit_that_fails_is_named_without_waiting_for_the_later_steps() {
    let host = judging([failing("the first fails"), passing(), passing()])
        .taking("c2", NEVER)
        .taking("c3", NEVER);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!(found.red, Some((0, failing("the first fails"))));
    assert_eq!((found.steps, found.before), (1, None));
    assert_eq!(host.stopped(), ["c2", "c3"]);
}

// A later step that fails first waits for the steps before it, and the commit named is the first that fails after the
// last that passed: the second, whose earlier commit passes after it failed, without waiting for the third. Where a pass
// comes after the failure of an earlier commit and before the search is settled, it clears that failure. Fails where
// the search names a commit before those before it are judged, or keeps a failure a later pass cleared.
#[tokio::test(start_paused = true)]
async fn a_later_failure_waits_for_the_commits_before_it() {
    let host = judging([passing(), failing("the second fails"), passing()])
        .taking("c1", 20)
        .taking("c3", NEVER);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!(found.red, Some((1, failing("the second fails"))));
    assert_eq!(found.before, Some(passing()));
    assert_eq!(host.stopped(), ["c3"]);

    let host = judging([passing(), failing("the second fails"), passing()])
        .taking("c1", NEVER)
        .taking("c3", 20);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!(found.red.map(|(at, _)| at), Some(3));
    assert_eq!(host.stopped(), ["c1"]);
}

// A commit held whose earlier commits all passed holds the lot without waiting for the commit after it. Fails where the
// search waits for that step.
#[tokio::test(start_paused = true)]
async fn a_held_commit_after_passes_holds_the_lot_without_waiting_for_later_steps() {
    let host = judging([passing(), held(), passing()]).taking("c3", NEVER);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!((found.last, found.red), (held(), None));
    assert_eq!(host.stopped(), ["c3"]);
}

// A failure of the host on a step the search turns out not to need does not fail the round; on a step it needs, it does.
// Fails where any failed step fails the round, or a commit not judged is passed over.
#[tokio::test(start_paused = true)]
async fn a_host_failure_fails_the_round_only_where_the_search_needs_that_step() {
    let failure = || Err("GitHub did not answer".into());
    let host = judging([failing("the first fails"), passing(), passing()])
        .judges_commit("c2", failure())
        .taking("c1", 20)
        .taking("c3", NEVER);
    let found = found_on(&host).await.expect("judged").expect("not stopped");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));

    let host = judging([passing(), passing(), failing("the third fails")])
        .judges_commit("c2", failure())
        .taking("c1", 20);
    let failed = found_on(&host).await.expect_err("the second commit is needed");
    assert_eq!(failed.why, "GitHub did not answer");
}

#[tokio::test(start_paused = true)]
async fn a_required_search_read_404_ends_sibling_waits_without_canceling_their_runs() {
    let retry = || {
        Failed::refused("HTTP 404: Not Found (GET repos/o/r/actions/runs/12/jobs)")
            .with_http(404, "GET")
            .retry_known_read(true)
    };
    let host = judging([passing(), passing(), passing()])
        .noting_runs()
        .judges_commit("c1", Err(retry()))
        .taking("c1", 20)
        .taking("c2", NEVER)
        .taking("c3", NEVER);
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let branch = last(&place);
    let entries = entries();
    let repository = Mutex::new(());
    let mut stop = Stop::never();
    let checked = lot_verdict(
        &host,
        &branch,
        &entries,
        "m",
        (Asking::Round(RunId(9), 1), &repository),
        &mut stop,
    );
    let failed = tokio::time::timeout(std::time::Duration::from_millis(100), checked)
        .await
        .expect("the required read cannot wait for other verdicts")
        .expect_err("the check must be retried");
    assert_eq!(failed, retry());
    let mut stopped = host.stopped();
    stopped.sort();
    assert_eq!(stopped, ["c2", "c3"]);
    assert_eq!(host.told_cancels(), [false, false]);
    assert_eq!(stop.ran().len(), 4, "the round retains every run");

    let host = judging([passing(), passing(), failing("the third fails")])
        .judges_commit("c1", Err(retry()))
        .taking("c1", 10)
        .taking("c3", 20);
    let found = found_on(&host).await.unwrap().unwrap();
    assert_eq!(found.red.map(|(at, _)| at), Some(2));
    assert!(
        host.stopped().is_empty(),
        "a later passing commit ruled out the faulty read"
    );
}

/// What the lot of four comes to, given what each commit before the last comes to (`p` passes, `f` fails, `h` is held,
/// `e` is a failure of the host) and after how many milliseconds: worked out from what is asked of the search, not from
/// its code. After each moment at which answers arrive, the commits after the last known to pass are read in order: the
/// first that fails is sent back and the first held holds the lot, once every one before it is known; where one is not
/// known, the search goes on. Gives the outcome, none where the search never has one, and the moment it has it.
fn answered(before: [char; 3], after: [u64; 3]) -> (Option<(char, usize)>, u64) {
    let mut moments = after.to_vec();
    moments.sort_unstable();
    for now in moments {
        let known = |at: usize| (after[at] <= now && before[at] != 'e').then(|| before[at]);
        let from = (0..3).rev().find(|&at| known(at) == Some('p')).map_or(0, |at| at + 1);
        let read = (from..3).find_map(|at| match known(at) {
            None => Some(None),
            Some('p') => None,
            Some(came) => Some(Some((came, at))),
        });
        // default: every commit after the last pass is read and none fails: the last, which failed, is sent back.
        let read = read.unwrap_or(Some(('f', 3)));
        if read.is_some() {
            return (read, now);
        }
    }
    (None, u64::MAX)
}

// Every mix of passing, failing, held and unjudgeable commits before a failing last, in every order of their answers,
// those that arrive together included: the search ends at the first moment the answers settle it, with the outcome they
// settle, tells exactly the steps still under way to stop, counts the answers it had, and fails the round only where it
// never has an outcome. Fails where the search ends early or late, keeps a failure a pass cleared, or fails or passes
// over a failure of the host against the rule (`answered`).
#[tokio::test(start_paused = true)]
async fn the_search_ends_when_the_answers_in_settle_it_in_every_order_of_their_arrival() {
    let kinds = ['p', 'f', 'h', 'e'];
    let verdict = |came: char, at: usize| match came {
        'p' => Ok(Some(passing())),
        'f' => Ok(Some(failing(&format!("f{at}")))),
        'h' => Ok(Some(Verdict {
            held: Some(format!("h{at}")),
            ..Verdict::default()
        })),
        _ => Err(format!("e{at}").into()),
    };
    for mix in 0..64 {
        let before = [kinds[mix / 16], kinds[mix / 4 % 4], kinds[mix % 4]];
        for order in 0..27 {
            let ranks: [u64; 3] = [order / 9, order / 3 % 3, order % 3];
            // Ranks that leave one out give an order of arrival that lower ranks give already.
            if ranks.iter().any(|&rank| (0..rank).any(|lower| !ranks.contains(&lower))) {
                continue;
            }
            let after = ranks.map(|rank| 10 * (rank + 1));
            let said = format!("{before:?} after {after:?}");
            let mut host = Fake::new("m").together().judges_commit("c4", Ok(Some(failing("f3"))));
            for at in 0..3 {
                let commit = format!("c{}", at + 1);
                host = host
                    .judges_commit(&commit, verdict(before[at], at))
                    .taking(&commit, after[at]);
            }
            let found = found_on(&host).await;
            let (outcome, when) = answered(before, after);
            let Some((came, at)) = outcome else {
                let first = before.iter().position(|&came| came == 'e').expect("an unjudged commit");
                assert_eq!(found.expect_err(&said).why, format!("e{first}"), "{said}");
                continue;
            };
            let found = found.expect(&said).expect("not stopped");
            if came == 'h' {
                assert_eq!((found.last.held, found.red), (Some(format!("h{at}")), None), "{said}");
            } else {
                let red = found.red.map(|(at, verdict)| (at, verdict.failed));
                assert_eq!(red, Some((at, Some(format!("f{at}")))), "{said}");
                assert_eq!(found.before, (at > 0).then(passing), "{said}");
            }
            let had = (0..3).filter(|&at| after[at] <= when && before[at] != 'e').count();
            assert_eq!(found.steps as usize, had, "{said}");
            let stopped: Vec<String> = (0..3)
                .filter(|&at| after[at] > when)
                .map(|at| format!("c{}", at + 1))
                .collect();
            assert_eq!(host.stopped(), stopped, "{said}");
        }
    }
}

// A round told to stop before its search is settled settles none after, whatever verdicts still arrive: no step is told
// that the search has no need of it, which would have it cancel runs the round given again reads. Verdicts that arrive
// after the stop cannot produce a result for the stopped lot.
#[tokio::test(start_paused = true)]
async fn a_round_told_to_stop_settles_no_search_after() {
    let until = Arc::new(Notify::new());
    let host =
        judging([failing("the first fails"), passing(), passing()]).holding_of(&["c1", "c2", "c3"], until.clone());
    let entries = entries();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let repository = Mutex::new(());
    let branch = last(&place);
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let asking = (Asking::Round(RunId(9), 1), &repository);
    let search = lot_verdict(&host, &branch, &entries, "m", asking, &mut stop);
    let release = async {
        tokio::time::timeout(std::time::Duration::from_secs(1), async {
            while judged(&host).len() < entries.len() {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .expect("all search steps start");
        tell.send_replace(true);
        until.notify_waiters();
    };
    let (found, ()) = tokio::join!(search, release);
    assert!(found.expect("the stopped search does not fail").is_none());
    assert_eq!(host.settled_without(), Vec::<String>::new());
}

// The round is told to stop while the steps of its search run together, each with a stop of its own: the runs they asked
// for are among the round's, which cancels them where its lot is listed anew. Fails where only the runs asked for
// before the search are.
#[tokio::test(start_paused = true)]
async fn a_round_told_to_stop_holds_the_runs_each_step_of_its_search_asked_for() {
    let host = judging([passing(), passing(), passing()])
        .noting_runs()
        .taking("c1", 60_000)
        .taking("c2", 60_000)
        .taking("c3", 60_000);
    let entries = entries();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let repository = Mutex::new(());
    let branch = last(&place);
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let asking = (Asking::Round(RunId(9), 1), &repository);
    let search = lot_verdict(&host, &branch, &entries, "m", asking, &mut stop);
    let told_later = async {
        tokio::time::sleep(std::time::Duration::from_millis(1)).await;
        tell.send_replace(true);
    };
    let (found, ()) = tokio::join!(search, told_later);
    assert!(found.expect("judged").is_none());
    let ran: Vec<String> = stop.ran().into_iter().map(|run| run.call).collect();
    assert_eq!(ran, ["c4", "c1", "c2", "c3"]);
}

// A failure of the host on a commit the search needs fails the round only once the other judgments have ended. Fails
// where the round ends while judgments are still asked for, which would leave their runs unread.
#[tokio::test]
async fn a_host_failure_waits_for_the_other_judgments_to_end() {
    let until = Arc::new(Notify::new());
    let host = judging([passing(), failing("the second fails"), failing("the third fails")])
        .judges_commit("c1", Err("GitHub did not answer".into()))
        .holding_of(&["c2", "c3"], until.clone());
    let found = found_on(&host);
    tokio::pin!(found);
    assert!(
        tokio::time::timeout(std::time::Duration::from_millis(20), &mut found)
            .await
            .is_err(),
        "the round ended with judgments under way"
    );
    until.notify_waiters();
    let failed = found.await.expect_err("the round fails");
    assert_eq!(failed.why, "GitHub did not answer");
}

/// What a commit comes to in the tables below: passes, fails or held.
const KINDS: [char; 3] = ['p', 'f', 'h'];

/// The rule a lot judged together follows, worked out from the commits' results alone: the first to fail after the last
/// earlier commit that passes is sent back, the last where none before it does, unless a commit held lies between the
/// two, which holds the lot. `before` is what each commit before the last came to.
fn ruled(before: &[char]) -> Option<usize> {
    let from = before.iter().rposition(|&came| came == 'p').map_or(0, |at| at + 1);
    for (at, &came) in before.iter().enumerate().skip(from) {
        match came {
            'f' => return Some(at),
            'h' => return None,
            _ => {}
        }
    }
    Some(before.len())
}

/// The search as it was before commits could be judged together, halving one at a time: the commits it asked for, in
/// order, and the place of the one it sent back, none where one it asked for was held.
fn halved(before: &[char]) -> (Vec<usize>, Option<usize>) {
    let (mut from, mut to, mut asked) = (0, before.len(), Vec::new());
    while from < to {
        let at = from + (to - from) / 2;
        asked.push(at);
        match before[at] {
            'h' => return (asked, None),
            'f' => to = at,
            _ => from = at + 1,
        }
    }
    (asked, Some(to))
}

// Every mix of passing, failing and held commits before a failing last, for lots of up to six, and of passing and failing
// ones for lots of seven and eight, so that the test stays short. Judged together, every
// earlier commit is asked for and the work sent back, or the hold, is what the rule gives from all the results
// (`ruled`); judged one at a time, the commits asked for, their order and the outcome are those of the halving the
// search did before (`halved`). Fails where a mix is read otherwise, or a host judging one at a time is asked anew.
#[tokio::test]
async fn every_mix_of_verdicts_is_read_by_the_rule_together_and_as_halving_did_one_at_a_time() {
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let repository = Mutex::new(());
    let branch = last(&place);
    for n in 1..=8u32 {
        let kinds = if n <= 6 { KINDS.len() } else { 2 };
        let entries: Vec<_> = (1..=u64::from(n))
            .map(|work| LotEntry {
                work,
                item: work,
                head: format!("h{work}"),
                commit: format!("c{work}"),
            })
            .collect();
        let last_commit = format!("c{n}");
        for mix in 0..kinds.pow(n - 1) {
            let before: Vec<char> = (0..n - 1).map(|at| KINDS[mix / kinds.pow(at) % kinds]).collect();
            for together in [false, true] {
                let mut host = Fake::new("m").judges_commit(&last_commit, Ok(Some(failing("the last fails"))));
                for (at, came) in before.iter().enumerate() {
                    let verdict = match came {
                        'p' => passing(),
                        'f' => failing("fails"),
                        _ => held(),
                    };
                    host = host.judges_commit(&format!("c{}", at + 1), Ok(Some(verdict)));
                }
                host.together = together;
                let mut stop = Stop::never();
                let asking = (Asking::Round(RunId(9), 1), &repository);
                let found = lot_verdict(&host, &branch, &entries, "m", asking, &mut stop)
                    .await
                    .expect("judged")
                    .expect("not stopped");
                let (asked, sent_back) = match together {
                    true => ((0..before.len()).collect(), ruled(&before)),
                    false => halved(&before),
                };
                let said = format!("{before:?}, together: {together}");
                let asked: Vec<_> = (asked.iter()).map(|at| format!("c{}", at + 1)).collect();
                assert_eq!(judged(&host)[1..], asked, "{said}");
                assert_eq!(found.steps as usize, asked.len(), "{said}");
                assert_eq!(found.red.map(|(at, _)| at), sent_back, "{said}");
                assert_eq!(found.last.held.is_some(), sent_back.is_none(), "{said}");
            }
        }
    }
}

// A host that runs the whole check at each step of the search has its verdict on the commit before the first failing one
// already: it gives it for the works before that one where the whole check is what failed the last commit, and judges
// nothing where only a part of it did. Fails where a step that ran a part is taken for the whole check.
#[tokio::test]
async fn a_step_that_ran_the_whole_check_is_the_verdict_on_the_works_before_the_failing_one() {
    let repo = crate::git::tests::Repo::new("true");
    let host = repo.local();
    let place = Place {
        branch: "w/4".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let entries = entries();
    let before = Verdict {
        by: Some("the step".to_string()),
        ..Verdict::default()
    };
    let named = Part::Named {
        tests: vec!["tools::tests::b".to_string()],
        checks: Vec::new(),
        new_tests: Vec::new(),
    };
    let judged = Completion::Judged(Box::new(before.clone()));
    for (part, expected) in [
        (None, judged.clone()),
        (Some(Part::Whole), judged),
        (Some(named), Completion::Unrun),
    ] {
        let last_verdict = Verdict {
            part: part.clone(),
            ..failing("the last fails")
        };
        let found = Found {
            last: &last_verdict,
            before: &before,
            searched: (WorkNumber(4), Asking::Round(RunId(9), 1)),
        };
        let completed = host
            .complete(
                &last(&place),
                Manifest::new("m", &entries[..2]).expect("a lot of two"),
                &(),
                found,
                Asking::Round(RunId(10), 1),
                &Mutex::new(()),
                &mut Stop::never(),
            )
            .await
            .expect("the host answers");
        assert_eq!(completed, expected, "{part:?}");
    }
}
