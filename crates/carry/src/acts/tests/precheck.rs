//! The act that checks a waiting work before its turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked),
//! in a real repository with the fake host: the commit judged is the work on the works beneath it, only the declared
//! workflows' part is asked for, nothing lands, the check's block is written only for a failure on main itself or as the
//! driver asks, and a failure main has as well sends nothing back.

use std::collections::BTreeMap;
use std::sync::Arc;

use decide::{CellId, Outsider, Written};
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
        batch: false,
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
pub(crate) fn round(asked: &str, before: Option<&str>) -> Round {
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
        project_notice: None,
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
    let asked = format!(
        "Check {} before its turn, on top of W1 at {}, on main at {main}.",
        heads[1], heads[0]
    );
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
    let asked = format!(
        "Check {} before its turn, on top of main alone, on main at {main}.",
        heads[1]
    );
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
    let asked = format!(
        "Check {} before its turn, on top of main alone, on main at {main}.",
        heads[1]
    );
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
    let stale = format!(
        "Check {} before its turn, on top of main alone, on main at {main}.",
        heads[0]
    );
    let handed = carried(&acts, &repo, &round(&stale, None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("none"))]);
    // Only main is read: nothing is judged.
    assert_eq!(acts.inner.host.asked(), [Asked::Main]);
}

// A commit of the work's own since the ask, under a merge of main, moves the head: nothing is judged. Fails where the run
// gives a verdict.
#[tokio::test]
async fn a_commit_of_the_works_own_under_a_merge_of_main_gives_no_verdict() {
    gives_no_verdict_after(|place| {
        commit(&place.dir, "d.txt", "x\n");
        take_main_in(place);
    })
    .await;
}

// So does a merge of main amended to hold a change of its own.
#[tokio::test]
async fn a_merge_of_main_amended_with_a_change_gives_no_verdict() {
    gives_no_verdict_after(|place| {
        take_main_in(place);
        std::fs::write(place.dir.join("d.txt"), "x\n").expect("the file is written");
        run(&place.dir, &["add", "d.txt"]);
        run(&place.dir, &["commit", "-q", "--amend", "--no-edit"]);
    })
    .await;
}

/// Holds that a run of work 2 asked before `change` was made to its branch, main having moved, judges nothing.
async fn gives_no_verdict_after(change: impl Fn(&git::Place)) {
    let repo = Repo::new("true");
    let (heads, _) = started(&repo).await;
    let main = commit(&repo.project.repo, "c.txt", "x\n");
    change(&repo.place(WorkNumber(2)));
    let acts = acts(&repo, Fake::new(&main));
    let handed = carried(&acts, &repo, &round(&asked_of(&heads, &main), None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("none"))], "{handed:?}");
    assert!(handed[0].2.contains("head of W2 has moved"), "{handed:?}");
    assert_eq!(acts.inner.host.asked(), [Asked::Main]);
}

// A work beneath that landed on main after the ask, its worktree still there, its tip so on main, is judged all the
// same. Fails where the run gives no verdict.
#[tokio::test]
async fn a_work_beneath_that_landed_since_the_ask_is_still_judged() {
    judges_after_the_work_beneath_landed(false).await;
}

#[tokio::test]
async fn a_work_beneath_that_took_main_in_and_landed_since_the_ask_is_still_judged() {
    judges_after_the_work_beneath_landed(true).await;
}

async fn judges_after_the_work_beneath_landed(took_main_in: bool) {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    if took_main_in {
        main_taken_in(&repo, &[1]);
    }
    let place = repo.place(WorkNumber(1));
    run(
        &repo.project.repo,
        &["merge", "-q", "--no-ff", "-m", "Land W1", &place.branch],
    );
    let landed = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&landed).judges(Ok(Some(Verdict::default()))));
    let handed = carried(&acts, &repo, &round(&asked_of(&heads, &main), None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("green"))], "{handed:?}");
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
    let asked = format!(
        "Check {} before its turn, on top of main alone, on main at {main}.",
        heads[1]
    );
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
    let asked = format!(
        "Check {} before its turn, on top of W1 at {}, on main at {main}.",
        heads[1], heads[0]
    );
    carried(&acts, &repo, &round(&asked, None)).await;
    let judged = &acts.inner.host.manifests()[0].1;
    let tree = |commit: &str| run(&repo.project.repo, &["rev-parse", &format!("{commit}^{{tree}}")]);
    let judged: Vec<String> = judged.iter().map(|entry| tree(&entry.commit)).collect();
    assert_eq!(judged, landed.map(|commit| tree(&commit)));
}

/// Main moved by a file of its own, and merged into the branch of each of these works, as the engine does as a run of
/// an agent starts; gives main's head.
fn main_taken_in(repo: &Repo, works: &[u64]) -> String {
    let main = commit(&repo.project.repo, "c.txt", "x\n");
    for &n in works {
        take_main_in(&repo.place(WorkNumber(n)));
    }
    main
}

fn take_main_in(place: &git::Place) {
    run(&place.dir, &["merge", "-q", "--no-ff", "-m", "Take main in", "main"]);
}

// A merge of main on top of a branch is no change of the work: the run judges the works at the heads asked, in commits
// with the trees the check of their branches makes, each the merge of the branch onto the commit before it. Fails where
// the run gives no verdict, or a head or a tree differs.
#[tokio::test]
async fn a_merge_of_main_on_top_of_the_branches_is_no_move_of_their_heads() {
    let repo = Repo::new("true");
    let (heads, _) = started(&repo).await;
    let main = main_taken_in(&repo, &[1, 2]);
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let handed = carried(&acts, &repo, &round(&asked_of(&heads, &main), None)).await;
    assert_eq!(said(&handed), [("precheck_run", Some("green"))], "{handed:?}");
    let judged = &acts.inner.host.manifests()[0].1;
    let of: Vec<&str> = judged.iter().map(|entry| entry.head.as_str()).collect();
    assert_eq!(of, [heads[0].as_str(), heads[1].as_str()]);
    let mut before = main;
    for entry in judged {
        let branch = repo.place(WorkNumber(entry.work)).branch;
        assert_eq!(
            run(
                &repo.project.repo,
                &["rev-parse", &format!("{}^{{tree}}", entry.commit)]
            ),
            run(&repo.project.repo, &["merge-tree", "--write-tree", &before, &branch]),
        );
        before.clone_from(&entry.commit);
    }
}

/// The commit a run before the turn of work 2 on work 1 judges, its ask written at `AT`.
async fn judged_before_turn(repo: &Repo, heads: &[String], main: &str) -> String {
    let acts = acts(repo, Fake::new(main).judges(Ok(Some(Verdict::default()))));
    carried(&acts, repo, &round(&asked_of(heads, main), None)).await;
    acts.inner.host.manifests()[0].1[1].commit.clone()
}

/// The ask of a run of work 2 on work 1.
fn asked_of(heads: &[String], main: &str) -> String {
    format!(
        "Check {} before its turn, on top of W1 at {}, on main at {main}.",
        heads[1], heads[0]
    )
}

/// A round of the check of work 2 whose run before its turn, asked by the run 7, is to be followed.
fn following(heads: &[String], main: &str) -> Round {
    let mut round = round(&asked_of(heads, main), None);
    let mut kept = (*round.kept).clone();
    write(&mut kept, "head", &heads[1], None);
    let asked_at = decide::latest_version(&kept.records, &"precheck".into(), None).expect("the run's ask");
    let follow = format!(
        "Follow run 7, asked at {}, of the check of {} on top of W1 at {}, on main at {main}.",
        asked_at.0, heads[1], heads[0]
    );
    write(&mut kept, "precheck", &follow, None);
    round.kept = Arc::new(kept);
    round
}

// The run followed makes the commits the run before the turn made and asks for their verdict by the name of its run, so
// that the host finds the runs it asked for, as after a restart. Fails where the commits or the name differ.
#[tokio::test]
async fn a_followed_run_judges_the_commits_of_the_run_before_the_turn() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    follows_the_commits(&repo, &heads, &main).await;
}

#[tokio::test]
async fn a_followed_run_judges_the_same_commits_of_branches_that_took_main_in() {
    let repo = Repo::new("true");
    let (heads, _) = started(&repo).await;
    let main = main_taken_in(&repo, &[1, 2]);
    follows_the_commits(&repo, &heads, &main).await;
}

async fn follows_the_commits(repo: &Repo, heads: &[String], main: &str) {
    let judged = judged_before_turn(repo, heads, main).await;
    let acts = acts(
        repo,
        Fake::new(main).judges(Ok(Some(verdict(Some("the proof failed"), None)))),
    );
    let round = following(heads, main);
    let followed = super::precheck::followed(&round)
        .expect("read")
        .expect("the run is followed");
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let mut stop = Stop::never();
    let failed = (acts.inner)
        .follow_run(&round, acts.inner.host.as_ref(), &branch, &followed, &mut stop)
        .await
        .0
        .expect("it failed");
    assert!(
        failed.contains("the proof failed") && failed.contains(&judged),
        "{failed}"
    );
    assert_eq!(acts.inner.host.asked(), [Asked::Part(judged, Part::BeforeTurn)]);
    assert_eq!(acts.inner.host.askings(), [Asking::Round(RunId(7), 1)]);
}

/// The commit the whole check of work 2 alone makes.
async fn landed_alone(repo: &Repo, main: &str) -> String {
    let host = Fake::new(main).judges(Ok(Some(Verdict::default())));
    let place = repo.place(WorkNumber(2));
    let (lots, repository) = (crate::acts::lot::Lots::default(), Mutex::new(()));
    let list = [WorkNumber(2)];
    let mut stop = Stop::never();
    let checked = super::lots::checked(repo, &host, &place, (&lots, &list, list[0]), &repository, &mut stop);
    checked.await.expect("checked").expect("not stopped").commit
}

/// Carries out the check of work 2 alone, following its run before the turn, the whole check of the last commit said to
/// have failed already where `failed_before`.
async fn checked_following(acts: &Acts<Fake>, repo: &Repo, round: &Round, failed_before: bool) -> Checked {
    let checked = stopped_following(acts, repo, round, failed_before, Stop::never()).await;
    checked.expect("not stopped")
}

/// As [`checked_following`], by a round that `stop` tells to stop; none where it was.
async fn stopped_following(
    acts: &Acts<Fake>,
    repo: &Repo,
    round: &Round,
    failed_before: bool,
    mut stop: Stop,
) -> Option<Checked> {
    let followed = super::precheck::followed(round)
        .expect("read")
        .expect("the run is followed");
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let protecting = Protecting {
        tree: "design/".to_string(),
        ..Protecting::default()
    };
    let (kept, tree) = (Work::default(), super::words().tree);
    let mut looking = crate::branch::Looking::nothing();
    let mut gate = Gate {
        branch: &mut looking,
        wrote: &|_, _| {},
        reviewed: None,
        judged: None,
        protecting: &protecting,
        work: &kept,
        holds: false,
        tree: &tree,
    };
    let failed_whole = Arc::new(std::sync::atomic::AtomicBool::new(failed_before));
    stop.tells_failed(failed_whole.clone());
    let checked = (acts.inner).check_following(
        (round, &followed, &failed_whole),
        acts.inner.host.as_ref(),
        &branch,
        (Asking::Round(RunId(2), 1), AT, &mut stop, &|_, _| false),
        &mut gate,
        None,
    );
    checked.await.expect("checked")
}

// The followed run fails while the whole check goes on: the work fails in the words of the run, and what the check waits
// for is told to stop. Fails where the check waits for its own verdict.
#[tokio::test]
async fn a_followed_failure_fails_the_work_before_the_whole_check_ends() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let before = judged_before_turn(&repo, &heads, &main).await;
    let landed = landed_alone(&repo, &main).await;
    let host = Fake::new(&main)
        .noting_runs()
        .judges_commit(&before, Ok(Some(verdict(Some("the proof failed"), None))))
        .taking(&landed, 60_000);
    let acts = acts(&repo, host);
    let checked = checked_following(&acts, &repo, &following(&heads, &main), false).await;
    let failed = checked.failed.expect("the work fails");
    assert!(
        failed.contains("the proof failed") && failed.contains(&before),
        "{failed}"
    );
    assert!(!checked.made);
    assert_eq!(acts.inner.host.stopped(), std::slice::from_ref(&landed));
    // Only the stopped whole check's own workflow is cancelled.
    assert_eq!(acts.inner.host.cancelled_ahead(), [vec![landed]]);
}

// The followed run passes, or still goes on as the work lands: the whole check decides, and the run still going is told
// its runs are read by nothing. Fails where the check waits for the run, or the run goes on.
#[tokio::test]
async fn a_work_that_lands_ends_the_run_it_followed() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let before = judged_before_turn(&repo, &heads, &main).await;
    let landed = landed_alone(&repo, &main).await;
    let host = Fake::new(&main)
        .judges_commit(&landed, Ok(Some(Verdict::default())))
        .taking(&before, 60_000);
    let acts = acts(&repo, host);
    let checked = checked_following(&acts, &repo, &following(&heads, &main), false).await;
    assert_eq!((checked.failed, checked.commit), (None, landed));
    assert_eq!(acts.inner.host.stopped(), [before]);
}

// The followed run fails after the whole check of the lot's last commit has: the search for the work that fails
// decides, so the check goes on to its own verdict. Fails where the work fails in the words of the followed run.
#[tokio::test]
async fn a_followed_failure_after_the_whole_check_failed_stops_nothing() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let host = Fake::new(&main)
        .judges_before_turn(Ok(Some(verdict(Some("the proof failed"), None))))
        .judges(Ok(Some(verdict(Some("the whole check failed"), None))))
        .taking_whole(20);
    let acts = acts(&repo, host);
    let checked = checked_following(&acts, &repo, &following(&heads, &main), true).await;
    let failed = checked.failed.expect("the work fails");
    assert!(failed.contains("the whole check failed"), "{failed}");
    assert!(!failed.contains("the proof failed"), "{failed}");
}

// A host whose verdicts read no earlier runs, as the local host, is asked nothing to follow one, which would run the
// whole of it again. Fails where a verdict is asked for.
#[tokio::test]
async fn a_host_that_reads_no_earlier_runs_is_asked_to_follow_none() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let mut host = Fake::new(&main);
    host.follows_none = true;
    let acts = acts(&repo, host);
    let round = following(&heads, &main);
    let followed = super::precheck::followed(&round)
        .expect("read")
        .expect("the run is followed");
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let mut stop = Stop::never();
    let failed = (acts.inner)
        .follow_run(&round, acts.inner.host.as_ref(), &branch, &followed, &mut stop)
        .await
        .0;
    assert_eq!(failed, None);
    assert_eq!(acts.inner.host.asked(), []);
}

// The followed run finds no failure of the work: main fails as well, the run cannot be read, or it gives no verdict. The
// check then goes on as without it. Fails where the words of a failure are given.
#[tokio::test]
async fn a_followed_run_with_no_failure_of_the_work_says_nothing() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    for judged in [
        Ok(Some(verdict(None, Some("main fails it")))),
        Err(Failed::passing("GitHub answered 502")),
        Ok(None),
    ] {
        let acts = acts(&repo, Fake::new(&main).judges(judged));
        let round = following(&heads, &main);
        let followed = super::precheck::followed(&round)
            .expect("read")
            .expect("the run is followed");
        let place = repo.place(round.work);
        let branch = branch_of(&place, round.work);
        let mut stop = Stop::never();
        let failed = (acts.inner)
            .follow_run(&round, acts.inner.host.as_ref(), &branch, &followed, &mut stop)
            .await
            .0;
        assert_eq!(failed, None);
        assert_eq!(acts.inner.host.asked().len(), 1);
    }
}

// A follow the check has answered, or of a head the work has moved from, is followed by no later check, which would fail
// the work again on what the run found. Fails where one is.
#[tokio::test]
async fn a_follow_answered_or_of_another_head_is_not_followed() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let followed = |round: &Round| super::precheck::followed(round).expect("read").is_some();
    let round = following(&heads, &main);
    assert!(followed(&round));
    for (block, content) in [("check", "It failed."), ("head", "another")] {
        let mut later = round.clone();
        write(Arc::make_mut(&mut later.kept), block, content, None);
        assert!(!followed(&later), "{block}");
    }
}

// The round is told to stop with nothing keeping the followed runs: the check waits until the run followed has cancelled
// them. Fails where the check returns while they are being cancelled, which ends the cancelling.
#[tokio::test]
async fn a_check_told_to_stop_waits_for_the_followed_runs_to_be_cancelled() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let before = judged_before_turn(&repo, &heads, &main).await;
    let landed = landed_alone(&repo, &main).await;
    let host = Fake::new(&main)
        .taking(&landed, 60_000)
        .taking(&before, 60_000)
        .cancelling(20);
    let acts = acts(&repo, host);
    let (told, stopped) = tokio::sync::watch::channel(false);
    let round = following(&heads, &main);
    let checking = stopped_following(&acts, &repo, &round, false, Stop::told_by(stopped));
    let tell = async {
        tokio::time::sleep(std::time::Duration::from_millis(30)).await;
        told.send_replace(true);
    };
    let (checked, ()) = tokio::join!(checking, tell);
    assert!(checked.is_none());
    assert!(
        acts.inner.host.stopped().contains(&before),
        "{:?}",
        acts.inner.host.stopped()
    );
}

// The followed run passes, having found something beyond the work, as a job that passed only when run again: the whole
// check decides, and hands that in. Fails where the pass is taken for a failure of the work, or what was found is lost.
#[tokio::test]
async fn what_a_followed_run_observes_is_handed_in_by_the_check() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let observed = Verdict {
        observations: vec!["the job proof may be flaky".to_string()],
        ..Verdict::default()
    };
    let host = Fake::new(&main)
        .judges_before_turn(Ok(Some(observed)))
        .judges(Ok(Some(Verdict::default())))
        .taking_whole(30);
    let acts = acts(&repo, host);
    let checked = checked_following(&acts, &repo, &following(&heads, &main), false).await;
    assert_eq!(checked.failed, None);
    assert_eq!(checked.observations, ["the job proof may be flaky"]);
}

// A round of the check before a turn is stopped as the work takes the turn: with its run asked to be followed it keeps
// the runs it asked for, and with the ask withdrawn it cancels them. Fails where either is the other way.
#[tokio::test]
async fn a_check_before_the_turn_stopped_for_a_follow_keeps_its_runs() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let followed = following(&heads, &main);
    let mut withdrawn = followed.clone();
    write(Arc::make_mut(&mut withdrawn.kept), "precheck", "", None);
    for (later, cancels) in [(followed, false), (withdrawn, true)] {
        let acts = acts(&repo, Fake::new(&main).taking_before_turn(60_000));
        let given = round(&asked_of(&heads, &main), None);
        let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
        let reply = || service::RoundReply::new(given.work, given.run, to.clone());
        acts.give(given.clone(), reply());
        acts.stop(later, reply());
        loop {
            if let service::Message::Happened {
                event: engine::Event::Returned { .. } | engine::Event::Failed { .. },
                ..
            } = said.recv().await.expect("the round ends")
            {
                break;
            }
        }
        assert_eq!(acts.inner.host.told_cancels(), [cancels]);
    }
}

/// The verdicts the host was asked for, in order: each has its beginning at the same place in the host's list of them.
fn verdicts_asked(acts: &Acts<Fake>) -> Vec<Asked> {
    (acts.inner.host.asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Verdict(_) | Asked::Part(..)))
        .collect()
}

// The host finds a run it dispatched among the latest runs of its workflow, else among those made since the call that
// asked for it began, and takes it for never made where the latest runs reach back past that time (decision
// a-run-is-found-by-the-time-its-call-began). The followed run was asked before the check's round began, so a follow
// that looks from the time of its own round loses a run pushed off the latest runs. Fails where the verdict of the
// followed run is asked from a time later than the ask it follows.
#[tokio::test]
async fn a_followed_run_is_looked_for_from_the_time_it_was_asked() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let host = Fake::new(&main)
        .judges_before_turn(Ok(Some(Verdict::default())))
        .judges(Ok(Some(Verdict::default())));
    let acts = acts(&repo, host);
    // The check's round began an hour after the run was asked.
    let stop = Stop::never().began(Some(work::Time(AT.0 + 3_600_000)));
    let round = following(&heads, &main);
    stopped_following(&acts, &repo, &round, false, stop)
        .await
        .expect("not stopped");
    let looked_from: Vec<Option<work::Time>> = (verdicts_asked(&acts).into_iter())
        .zip(acts.inner.host.began())
        .filter(|(asked, _)| matches!(asked, Asked::Part(_, Part::BeforeTurn)))
        .map(|(_, began)| began)
        .collect();
    assert!(
        matches!(looked_from[..], [Some(from)] if from.0 <= AT.0),
        "{looked_from:?}"
    );
}

// A check that follows a run is stopped as its lot's list is written anew with its work still in it: the round given on
// the new list follows the same run, so that run is not cancelled, and the runs of the whole check are (acceptance: the
// followed runs of a work that stays are neither cancelled nor asked for again). Fails where the followed verdict is
// told to cancel its runs, or the runs of the whole check are not cancelled.
#[tokio::test]
async fn a_following_check_stopped_for_another_list_keeps_the_run_it_follows() {
    let repo = Repo::new("true");
    let (heads, main) = started(&repo).await;
    let host = Fake::new(&main)
        .noting_runs()
        .taking_whole(60_000)
        .taking_before_turn(60_000);
    let designed = service::Swap::new(Protecting {
        tree: "design/".to_string(),
        ..Protecting::default()
    });
    let acts = acts(&repo, host).declared_by(designed);
    let mut round = following(&heads, &main);
    round.cell = (round.flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("check"))
        .expect("the flow has a check")
        .clone();
    // Of a cell the flow does not have no judge is found, so that the check is held to no head a review has seen.
    round.cell.id = CellId("unjudged".into());
    // The commit the check makes is dated by the first round of its run.
    let kept = Arc::make_mut(&mut round.kept);
    let at = kept.tick();
    kept.records.push_rounds(decide::Round { run: round.run, at });
    kept.moments.push(work::Moment {
        from: at,
        at: AT,
        launch: None,
        applied: None,
    });
    let mut later = round.clone();
    write(
        Arc::make_mut(&mut later.kept),
        "lot",
        "Checked and merged together, in this order: W2, W1.",
        None,
    );
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = || service::RoundReply::new(round.work, round.run, to.clone());
    acts.give(round.clone(), reply());
    let mut heard = Vec::new();
    let both = async {
        while verdicts_asked(&acts).len() < 2 {
            tokio::select! {
                Some(service::Message::Happened { event, .. }) = said.recv() => heard.push(format!("{event:?}")),
                () = tokio::time::sleep(std::time::Duration::from_millis(1)) => {}
            }
        }
    };
    let waited = tokio::time::timeout(std::time::Duration::from_secs(5), both).await;
    assert!(waited.is_ok(), "asked {:?}, said {heard:?}", verdicts_asked(&acts));
    let asked = verdicts_asked(&acts);
    let whole = asked
        .iter()
        .find_map(|ask| match ask {
            Asked::Verdict(commit) => Some(commit),
            _ => None,
        })
        .expect("the whole check asked for a workflow");
    let followed = asked
        .iter()
        .find_map(|ask| match ask {
            Asked::Part(commit, Part::BeforeTurn) => Some(commit),
            _ => None,
        })
        .expect("the followed check tracked its workflow");
    assert_ne!(whole, followed);
    acts.stop(later, reply());
    loop {
        if let service::Message::Happened {
            event: engine::Event::Returned { .. } | engine::Event::Failed { .. },
            ..
        } = said.recv().await.expect("the round ends")
        {
            break;
        }
    }
    assert_eq!(acts.inner.host.told_cancels(), [false, false]);
    assert_eq!(acts.inner.host.cancelled_ahead(), [vec![whole.clone()]]);
}

// The whole check of a lot's last commit is found failed by the last work's round, and the round of a work before it
// reads that. Fails where each round keeps a flag of its own.
#[test]
fn the_rounds_of_a_lot_see_the_whole_check_of_its_last_commit_fail() {
    use crate::acts::lot::{Act, Lots, failed_whole};
    let lots = Lots::default();
    let list = [WorkNumber(1), WorkNumber(2)];
    let [first, last] = list.map(|work| lots.place(Act::Check, Some(&list), work));
    let (mut one, mut two) = (Stop::never(), Stop::never());
    let seen = failed_whole(first.as_ref(), &mut one);
    failed_whole(last.as_ref(), &mut two);
    assert!(!seen.load(std::sync::atomic::Ordering::SeqCst));
    two.note_failed_whole();
    assert!(seen.load(std::sync::atomic::Ordering::SeqCst));
}
