//! A lot on the GitHub host: the verdict on its commits halves to the first that fails, each step the whole check of the
//! lot's last work, on the commit that work's check branch holds; and the lot lands by one atomic push of main and each
//! pull request's branch, which moves nothing where main moved.

use std::collections::BTreeSet;

use super::*;

/// The second work of a lot, beside the hub's own.
const SECOND: WorkNumber = WorkNumber(2);

fn red() -> Outcome {
    Outcome::Failed("failure".into())
}

/// The branch of the second work at the place.
fn second_branch(place: &Place) -> Branch<'_> {
    Branch {
        work: SECOND,
        item: store::ItemNumber(37),
        title: "Say goodbye",
        about: "Says goodbye to the user.",
        place,
        continues: None,
    }
}

/// The JUnit of a run in which `tools::tests::b`, which [`fast::junit`] fails, passed.
fn b_passed() -> Vec<(String, Vec<u8>)> {
    let xml =
        r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.3"/></testsuite></testsuites>"#;
    vec![("junit.xml".to_string(), xml.as_bytes().to_vec())]
}

/// The commit fails by its own change: its full workflows fail the lint and `tools::tests::b`, and run again the lint
/// fails again while the test passes; the lint passes on main's head.
fn fails(hub: &Hub, commit: &str) {
    let full = vec![check("lint", red()), check("test", red())];
    (hub.github()).of_workflow("ci.yml", commit, full, Some(("test-results", fast::junit())));
    let again = vec![check("lint", red()), passed("test")];
    (hub.github()).of_workflow("fast.yml", commit, again, Some(("test-results", b_passed())));
}

// Asked for the verdict on four commits whose last fails and whose third is the first that fails, the host runs the
// whole check of the lot's last work on the fourth, then the second, then the third, each pushed to that work's check
// branch before its run is asked for, and names the third, found in two steps. Fails where a step is judged on a commit
// its check branch does not hold, under another work or round, or where the search judges a commit it need not.
#[tokio::test]
async fn a_red_lot_is_halved_by_whole_checks_of_its_last_work_each_on_the_commit_its_check_branch_holds() {
    let hub = Hub::new();
    let first = hub.committed().await;
    let place = hub.place();
    let commits = [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
        commit(&place.dir, "four.txt", "Four.\n"),
    ];
    hub.green(&commits[0]);
    hub.green(&commits[1]);
    fails(&hub, &commits[2]);
    fails(&hub, &commits[3]);
    let main = hub.main_on_github();
    let on_main = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &main, on_main, Some(("test-results", b_passed())));
    // What the check branches hold as each run is asked for.
    let held = Arc::new(std::sync::Mutex::new(Vec::new()));
    let (bare, seen) = (hub.github().bare.clone(), held.clone());
    hub.github().on_dispatch(move || {
        let heads = run(
            &bare,
            &[
                "for-each-ref",
                "--format=%(refname:short) %(objectname)",
                "refs/heads/wf-check",
            ],
        );
        seen.lock().unwrap().push(heads);
    });
    let asking = hub.round();
    let judged = crate::host::lot_verdict(
        &*hub.host,
        &branch(&place),
        &commits,
        &main,
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the lot is judged")
    .expect("nothing stopped it");
    assert!(judged.last.failed.is_some(), "{judged:?}");
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(2), "the third: {judged:?}");
    assert_eq!(judged.steps, 2);
    let checking = check_branch(&branch(&place), asking);
    // The name each run is asked under, as the host names a run of the work's round on the commit.
    let given = hub.host.given();
    let named = |commit: &str| {
        let request = super::super::fast::Request {
            work: WORK,
            commit,
            asking,
            again: 0,
            first: false,
            given: &given,
        };
        hub.host.call(request, "ci.yml")
    };
    let held = held.lock().unwrap().clone();
    let full: Vec<(String, Vec<String>, String)> = (hub.dispatched().into_iter().zip(held))
        .filter_map(|(asked, heads)| match asked {
            Asked::Dispatch { workflow, inputs, .. } if workflow == "ci.yml" => {
                let input = |name: &str| (inputs.iter()).find(|(n, _)| n == name).map(|(_, v)| v.clone());
                let values = inputs.iter().map(|(_, v)| v.clone()).collect();
                Some((input("commit").unwrap_or_default(), values, heads))
            }
            _ => None,
        })
        .collect();
    let order: Vec<&str> = full.iter().map(|(commit, ..)| commit.as_str()).collect();
    let expected = [commits[3].as_str(), commits[1].as_str(), commits[2].as_str()];
    assert_eq!(order, expected, "the fourth, the second, the third");
    for (commit, values, heads) in &full {
        assert!(
            values.contains(&named(commit)),
            "run as the last work's round asks: {values:?}"
        );
        assert!(
            heads.lines().any(|line| line == format!("{checking} {commit}")),
            "{commit} is on {checking} as its run is asked for: {heads}"
        );
    }
}

/// Two works of a lot, each with its pull request open at its head, and the commits the check made of them, the first on
/// main's head and the second on the first, each made ready to land: the places, the commits and what each ready gave.
async fn two_ready(hub: &Hub) -> ([Place; 2], [String; 2], [Ready; 2]) {
    hub.committed().await;
    let c1 = hub.landing().await;
    let second = hub.repo.place(SECOND);
    let started = crate::acts::start(&hub.repo.project, &hub.host, &second_branch(&second), &Mutex::new(())).await;
    started.expect("the second work starts");
    let head = commit(&second.dir, "two.txt", "Two.\n");
    let landing = hub.landing_said(&second_branch(&second), &mut Stop::never()).await;
    let project = &hub.repo.project;
    let git::Merged::Clean(tree) = git::merge_of(project, &c1, &head).await.unwrap() else {
        panic!("the second work merges onto the first");
    };
    let at = work::Time(1_765_000_000_000);
    let c2 = git::land(project, &second, (&c1, &head, &tree), &landing, at)
        .await
        .unwrap();
    let first = hub.place();
    let mut stop = Stop::never();
    let ready = |readied: Result<Readied, NotMerged>| match readied {
        Ok(Readied::Ready(ready)) => ready,
        other => panic!("not ready: {other:?}"),
    };
    let r1 = ready(hub.host.ready(&branch(&first), &c1, 0, &mut stop).await);
    let r2 = ready(hub.host.ready(&second_branch(&second), &c2, 1, &mut stop).await);
    ([first, second], [c1, c2], [r1, r2])
}

/// The pushes the log holds, each the references it updated, by name, with the commit each was updated to.
fn pushes_logged(log: &std::path::Path) -> Vec<BTreeSet<(String, String)>> {
    let logged = std::fs::read_to_string(log).unwrap_or_default();
    (logged.split("push\n").filter(|push| !push.is_empty()))
        .map(|push| {
            (push.lines())
                .map(|line| match line.split(' ').collect::<Vec<_>>()[..] {
                    [_, new, name] => (name.to_string(), new.to_string()),
                    _ => panic!("a reference git gave the hook: {line}"),
                })
                .collect()
        })
        .collect()
}

// A lot of two lands by one atomic push that moves main to the second work's commit and each pull request's branch to
// its own work's commit; each work's merge is then settled as landed with its own commit. Fails where each work is
// pushed on its own, or where a pull request's branch is left at its work's head.
#[tokio::test]
async fn a_lot_lands_by_one_atomic_push_of_main_and_each_pull_requests_branch() {
    let hub = Hub::new();
    let (places, [c1, c2], [r1, r2]) = two_ready(&hub).await;
    let log = hub.repo.data.join("pushes.log");
    hub.github().log_pushes(&log);
    let pushed = hub.host.land(&[r1.clone(), r2.clone()]).await;
    assert!(matches!(pushed, Ok(Pushed::Landed)), "{pushed:?}");
    let one = BTreeSet::from([
        ("refs/heads/main".to_string(), c2.clone()),
        (r1.reference.clone(), c1.clone()),
        (r2.reference.clone(), c2.clone()),
    ]);
    assert_eq!(pushes_logged(&log), [one], "one push of main and both branches");
    let mut stop = Stop::never();
    let settled = (
        hub.host
            .settle(&branch(&places[0]), &r1, 0, &Pushed::Landed, &mut stop)
            .await,
        (hub.host)
            .settle(&second_branch(&places[1]), &r2, 1, &Pushed::Landed, &mut stop)
            .await,
    );
    assert_eq!(settled, (Ok(c1), Ok(c2.clone())));
    assert_eq!(hub.main_on_github(), c2);
}

// Where main moved on GitHub since the lot's first commit was made, the one push moves nothing, neither main nor a pull
// request's branch, and each work's merge is settled as moved, which runs its check again. Fails where a branch moves
// though main did not, or where a merge fails otherwise than as moved.
#[tokio::test]
async fn where_main_moved_the_lots_push_moves_nothing_and_each_merge_fails_as_moved() {
    let hub = Hub::new();
    let (places, _, [r1, r2]) = two_ready(&hub).await;
    let moved = hub.github().moves_main();
    let refused = hub.host.land(&[r1.clone(), r2.clone()]).await;
    let words = match refused {
        Ok(Pushed::Refused(words)) => words,
        other => panic!("the push is refused: {other:?}"),
    };
    let bare = &hub.github().bare;
    assert_eq!(hub.main_on_github(), moved);
    assert_eq!(
        run(bare, &["rev-parse", &r1.reference]),
        r1.head,
        "the first branch did not move"
    );
    assert_eq!(
        run(bare, &["rev-parse", &r2.reference]),
        r2.head,
        "the second branch did not move"
    );
    let refused = Pushed::Refused(words);
    let mut stop = Stop::never();
    let settled = [
        hub.host.settle(&branch(&places[0]), &r1, 0, &refused, &mut stop).await,
        (hub.host)
            .settle(&second_branch(&places[1]), &r2, 1, &refused, &mut stop)
            .await,
    ];
    for merged in settled {
        assert!(matches!(merged, Err(NotMerged::Moved { .. })), "{merged:?}");
    }
}
