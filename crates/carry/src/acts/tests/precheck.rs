//! The act that checks a waiting work before its turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked),
//! in a real repository with the fake host: the commit judged is the work on the works beneath it, only the declared
//! workflows' part is asked for, nothing lands, the check's block is written only for a failure on main itself or as the
//! driver asks, and a failure main has as well sends nothing back.

use std::collections::BTreeMap;
use std::sync::Arc;

use decide::{Outsider, Written};
use store::{First, Item, ItemNumber};

use super::*;
use crate::git::tests::{Repo, TAG, commit, run};
use crate::held::Stop;
use crate::host::fake::{Asked, Fake};
use crate::host::{Failed, Part, Verdict};

const AT: work::Time = work::Time(1_765_000_000_000);

/// The works 1 and 2 started on main, each with a file of its own committed on its branch; gives their heads and main.
async fn started(repo: &Repo) -> (Vec<String>, String) {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let mut heads = Vec::new();
    for (n, file) in [(1, "a.txt"), (2, "b.txt")] {
        let number = WorkNumber(n);
        let place = repo.place(number);
        let branch = branch_of(&place, number);
        (start(
            &repo.project,
            &Fake::new(&main),
            &branch,
            &Mutex::new(()),
            &Stop::never(),
        )
        .await)
            .expect("the work starts");
        commit(&place.dir, file, "x\n");
        heads.push(run(&place.dir, &["rev-parse", "HEAD"]));
    }
    (heads, main)
}

fn branch_of(place: &git::Place, work: WorkNumber) -> Branch<'_> {
    Branch {
        work,
        item: ItemNumber(work.0 + 100),
        title: "Greet the user",
        about: "",
        place,
        continues: None,
    }
}

fn acts(repo: &Repo, host: Fake) -> Acts<Fake> {
    Acts::new(
        Arc::new(host),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
}

fn write(kept: &mut Work, block: &str, content: &str, value: Option<&str>) {
    let at = kept.tick();
    kept.records.push_written(Written {
        block: block.into(),
        by: Outsider::Outside,
        matters: true,
        value: value.map(str::to_string),
        said_to: None,
        exchange: None,
        empty: content.is_empty() && value.is_none(),
        at,
    });
    kept.contents.insert((block.into(), at), content.into());
    kept.moments.push(work::Moment {
        from: at,
        at: AT,
        launch: None,
        applied: None,
    });
}

/// A round of the engineer flow's cell of the act `precheck` in the work 2, its block of the driver's saying `asked`,
/// after a run that found `before`, where it gives one.
fn round(asked: &str, before: Option<&str>) -> Round {
    let flow = super::completion::tests::engineer();
    let cell = (flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("precheck"))
        .expect("the flow has the cell of the act")
        .clone();
    let mut kept = Work::default();
    if let Some(before) = before {
        write(&mut kept, "precheck_run", before, Some("red"));
    }
    write(&mut kept, "precheck", asked, None);
    let records: BTreeMap<_, _> = [1, 2]
        .map(|n| (WorkNumber(n), (ItemNumber(n + 100), Arc::new(Work::default()))))
        .into();
    let first = First {
        title: "Greet the user".to_string(),
        level: None,
        project: None,
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    Round {
        ahead: records,
        work: WorkNumber(2),
        flow,
        cell,
        run: RunId(1),
        number: 1,
        given: work::Given::Task,
        item: Item::new(ItemNumber(102), work::Time(0), first, Vec::new()),
        kept: Arc::new(kept),
        lines: Default::default(),
        known_tests: Default::default(),
        account: None,
        named_items: Default::default(),
    }
}

/// Carries the round out; gives what the act came to, and fails where it says a verdict on a lot, which no check before a
/// turn does.
async fn ran(acts: &Acts<Fake>, repo: &Repo, round: &Round) -> Result<Done, Failed> {
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let values = vec!["green".to_string(), "red".to_string(), "none".to_string()];
    let outputs = [
        (BlockId::from("precheck_run"), Some(values)),
        (BlockId::from("check"), None),
    ];
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(round.work, round.run, to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let done = (acts.inner)
        .run_precheck(round, acts.inner.host.as_ref(), &branch, &outputs, &mut stop)
        .await;
    while let Ok(message) = said.try_recv() {
        let lot = matches!(
            message,
            service::Message::Happened {
                event: engine::Event::LotChecked { .. },
                ..
            }
        );
        assert!(!lot, "a check before a turn says no verdict on a lot");
    }
    done
}

/// Carries the round out; gives each block it handed in, with its value and content.
async fn carried(acts: &Acts<Fake>, repo: &Repo, round: &Round) -> Vec<(String, Option<String>, String)> {
    let done = ran(acts, repo, round).await.expect("the act does not fail");
    let Done::HandsIn(came) = done else {
        panic!("the act hands in");
    };
    (came.writes.iter())
        .map(|write| (write.block.to_string(), write.value.clone(), write.content.clone()))
        .collect()
}

fn verdict(failed: Option<&str>, held: Option<&str>) -> Verdict {
    Verdict {
        failed: failed.map(str::to_string),
        held: held.map(str::to_string),
        ..Verdict::default()
    }
}

fn said(handed: &[(String, Option<String>, String)]) -> Vec<(&str, Option<&str>)> {
    (handed.iter())
        .map(|(block, value, _)| (block.as_str(), value.as_deref()))
        .collect()
}

// The commit judged is the work on the works beneath it on main, and only the workflows run before a turn are asked for;
// a failure on works not yet landed writes no check, and main is as it was. Fails where the commit holds other works,
// the whole check is asked for, the check is written, or anything lands.
#[tokio::test]
async fn a_failure_on_works_beneath_is_said_and_sends_nothing_back_yet() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let host = Fake::new(&main).judges(Ok(Some(verdict(Some("the proof failed"), None))));
    let acts = acts(&repo, host);
    let asked = format!("Check {} before its turn, on top of W1 at {}.", heads[1], heads[0]);
    let handed = carried(&acts, &repo, &round(&asked, None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("red"))]);
    assert!(handed[0].2.contains("the proof failed"), "{handed:?}");
    let judged_commit = acts.inner.host.manifests()[0].1[1].commit.clone();
    assert!(handed[0].2.contains(&judged_commit), "{handed:?}");
    let [(base, works)] = &acts.inner.host.manifests()[..] else {
        panic!("one commit judged");
    };
    assert_eq!(base, &main);
    let judged: Vec<(u64, &str)> = works.iter().map(|w| (w.work, w.head.as_str())).collect();
    assert_eq!(judged, [(1, heads[0].as_str()), (2, heads[1].as_str())]);
    let tail = &works[1].commit;
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::Main, Asked::Part(tail.clone(), Part::BeforeTurn)]
    );
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), main);
}

// A failure on main alone is the work's own: the check's block says what the run's says, and the work is sent back.
#[tokio::test]
async fn a_failure_on_main_alone_writes_the_check() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let host = Fake::new(&main).judges(Ok(Some(verdict(Some("the proof failed"), None))));
    let acts = acts(&repo, host);
    let asked = format!("Check {} before its turn, on top of main alone.", heads[1]);
    let handed = carried(&acts, &repo, &round(&asked, None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("red")), ("check", None)]);
    assert_eq!(handed[0].2, handed[1].2);
}

// A pass, a failure main has as well, a fault of the host and a head that has moved since the ask send nothing back,
// and none of them fails the act.
#[tokio::test]
async fn a_pass_a_failure_of_main_and_a_moved_head_send_nothing_back() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let asked = format!("Check {} before its turn, on top of main alone.", heads[1]);
    for (judged, value) in [
        (Ok(Some(verdict(None, None))), "green"),
        (Ok(Some(verdict(None, Some("main fails it")))), "none"),
        (
            Err(crate::host::Failed::refused("the host refused the request")),
            "none",
        ),
    ] {
        let acts = acts(&repo, Fake::new(&main).judges(judged));
        let handed = carried(&acts, &repo, &round(&asked, None)).await;
        assert_eq!(said(&handed), [("precheck_run", Some(value))]);
    }
    let acts = acts(&repo, Fake::new(&main));
    let stale = format!("Check {} before its turn, on top of main alone.", heads[0]);
    let handed = carried(&acts, &repo, &round(&stale, None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("none"))]);
    // Only main is read: nothing is judged.
    assert_eq!(acts.inner.host.asked(), [Asked::Main]);
}

// Asked to send the work back, the act judges nothing and says in the check what the run found; asked nothing, it hands
// in nothing.
#[tokio::test]
async fn a_delivery_writes_what_the_run_found_and_an_empty_ask_writes_nothing() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let acts = acts(&repo, Fake::new(&main));
    let asked = format!(
        "Send back {} on what its check found before its turn, on top of W1 at {}.",
        heads[1], heads[0]
    );
    let handed = carried(&acts, &repo, &round(&asked, Some("It failed here."))).await;
    assert_eq!(said(&handed), [("check", None)]);
    assert_eq!(handed[0].2, "It failed here.");
    assert_eq!(carried(&acts, &repo, &round("", None)).await, []);
    assert_eq!(acts.inner.host.asked(), []);
}

// A missing runner and a fault in passing hand in nothing: the failure is given back, at which the round is held or tried
// again. Fails where the act says no verdict, or writes the check.
#[tokio::test]
async fn a_missing_runner_or_a_fault_in_passing_is_given_back() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let asked = format!("Check {} before its turn, on top of main alone.", heads[1]);
    for failed in [
        Failed::held("no runner", decide::Obstacle::NoRunner, None),
        Failed::passing("GitHub answered 502"),
    ] {
        let why = failed.why.clone();
        let acts = acts(&repo, Fake::new(&main).judges(Err(failed)));
        let given = ran(&acts, &repo, &round(&asked, None)).await;
        assert_eq!(given.err().map(|failed| failed.why), Some(why));
    }
}

// The commit a failure is found on holds what the check before the merge lands: each work's commit has the tree the lot's
// check makes for it. Fails where the two differ.
#[tokio::test]
async fn the_commits_judged_before_a_turn_have_the_trees_the_check_lands() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let list = [WorkNumber(1), WorkNumber(2)];
    let places = list.map(|work| repo.place(work));
    let host = Fake::new(&main).judges(Ok(Some(Verdict::default())));
    let (lots, repository) = (crate::acts::lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        super::lots::checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        super::lots::checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
    );
    let landed = [one, two].map(|checked| checked.expect("checked").expect("not stopped").commit);
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let asked = format!("Check {} before its turn, on top of W1 at {}.", heads[1], heads[0]);
    carried(&acts, &repo, &round(&asked, None)).await;
    let judged = &acts.inner.host.manifests()[0].1;
    let tree = |commit: &str| run(&repo.project.repo, &["rev-parse", &format!("{commit}^{{tree}}")]);
    let judged: Vec<String> = judged.iter().map(|entry| tree(&entry.commit)).collect();
    assert_eq!(judged, landed.map(|commit| tree(&commit)));
}
