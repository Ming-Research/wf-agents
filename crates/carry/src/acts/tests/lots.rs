//! The check and the merge of the works of a lot, each round taking its step in a real repository with the fake host:
//! the check makes each work's commit on the one before it and the lot's last work asks for one verdict, which each
//! work takes its share of; the merge makes each work ready, keeps every request and lands the lot by one push.

use std::sync::Arc;

use tokio::sync::{Notify, watch};

use super::*;
use crate::branch::Looking;
use crate::git::tests::{Repo, checkout_state, commit, other_branches, run, write_ignored};
use crate::host::fake::{Asked, Fake};
use crate::host::{Local, LotEntry, Pushed, Verdict};

/// When the run of each check began, which the commit it makes is dated by.
const AT: work::Time = work::Time(1_765_000_000_000);

/// The branch of the work in the repository, as a host is given it.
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

/// Starts each work on main and commits its file with its text on its branch: the works, their places, and main.
pub(crate) async fn started(repo: &Repo, works: &[(u64, &str, &str)]) -> (Vec<WorkNumber>, Vec<git::Place>, String) {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let (mut numbers, mut places) = (Vec::new(), Vec::new());
    for (n, file, text) in works {
        let number = WorkNumber(*n);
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
        commit(&place.dir, file, text);
        numbers.push(number);
        places.push(place);
    }
    (numbers, places, main)
}

/// Checks the work at this place in the lot the list makes, as its round of the check does, its run being its number.
pub(crate) async fn checked(
    repo: &Repo,
    host: &impl Host,
    place: &git::Place,
    lot: (&lot::Lots, &[WorkNumber], WorkNumber),
    repository: &Mutex<()>,
    stop: &mut Stop,
) -> Result<Option<Checked>, Failed> {
    let (lots, list, work) = lot;
    let in_lot = lots.place(lot::Act::Check, Some(list), work);
    let protecting = Protecting {
        tree: "design/".to_string(),
        ..Protecting::default()
    };
    let (kept, tree) = (Work::default(), words().tree);
    let mut looking = Looking::nothing();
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
    let asking = Asking::Round(RunId(work.0), 1);
    let branch = branch_of(place, work);
    let checks = &words().check;
    check(
        &repo.project,
        host,
        &branch,
        repository,
        (asking, AT, stop, &|_, _| false),
        checks,
        &mut gate,
        in_lot.as_ref(),
    )
    .await
}

/// Checks the three works of a lot together, in the order of the list, with the host: what each check gave, and the
/// host.
async fn three_checked(repo: &Repo, places: &[git::Place], list: &[WorkNumber], host: Fake) -> ([Checked; 3], Fake) {
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2, mut s3) = (Stop::never(), Stop::never(), Stop::never());
    let (one, two, three) = tokio::join!(
        checked(repo, &host, &places[0], (&lots, list, list[0]), &repository, &mut s1),
        checked(repo, &host, &places[1], (&lots, list, list[1]), &repository, &mut s2),
        checked(repo, &host, &places[2], (&lots, list, list[2]), &repository, &mut s3),
    );
    let each = [one, two, three].map(|c| c.expect("the work is checked").expect("nothing stopped it"));
    (each, host)
}

/// The outputs of the check's cell: its choice and its block of what failed.
fn outputs() -> Vec<(BlockId, Option<Vec<String>>)> {
    let values = vec!["yes".to_string(), "no".to_string(), "held".to_string()];
    vec![("checked".into(), Some(values)), ("check".into(), None)]
}

/// The first parent of the commit.
fn first_parent(repo: &Repo, commit: &str) -> String {
    run(&repo.project.repo, &["rev-parse", &format!("{commit}^1")])
}

fn heads(places: &[git::Place]) -> Vec<String> {
    places
        .iter()
        .map(|place| run(&place.dir, &["rev-parse", "HEAD"]))
        .collect()
}

fn assert_manifest(
    repo: &Repo,
    recorded: &(String, Vec<LotEntry>),
    base: &str,
    list: &[WorkNumber],
    heads: &[String],
    commits: &[String],
    merges: bool,
) {
    let (recorded_base, entries) = recorded;
    assert_eq!(recorded_base, base);
    assert_eq!(entries.len(), list.len());
    let mut parent = base;
    for (at, entry) in entries.iter().enumerate() {
        assert_eq!((entry.work, entry.item), (list[at].0, list[at].0 + 100));
        assert_eq!(entry.head, heads[at]);
        assert_eq!(entry.commit, commits[at]);
        let line = run(&repo.project.repo, &["rev-list", "--parents", "-n1", &entry.commit]);
        let mut expected = vec![entry.commit.as_str(), parent];
        if merges {
            expected.push(&heads[at]);
        }
        assert_eq!(line.split_whitespace().collect::<Vec<_>>(), expected);
        parent = &entry.commit;
    }
}

/// A verdict that fails, for this reason.
fn failing(why: &str) -> Verdict {
    Verdict {
        failed: Some(why.to_string()),
        ..Verdict::default()
    }
}

/// The commits the host was asked to judge, in order.
fn judged(host: &Fake) -> Vec<String> {
    (host.asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Verdict(commit) => Some(commit),
            _ => None,
        })
        .collect()
}

// A lot of three makes three commits, each on the one before it, the first on main, asks the host for one verdict, on
// the last, from the last work's round, and each work passes with its own commit on the first line of its choice; given
// again, its rounds make the same three commits. Fails where a commit is made on main instead of on the one before it,
// where a work before the last asks for a verdict of its own, or where a work's choice names another work's commit.
#[tokio::test]
async fn a_lot_of_three_makes_its_commits_one_on_another_and_its_last_work_asks_for_the_one_verdict() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let heads = heads(&places);
    let host = Fake::new(&main).judges(Ok(Some(Verdict::default())));
    let (each, host) = three_checked(&repo, &places, &list, host).await;
    let commits: Vec<String> = each.iter().map(|c| c.commit.clone()).collect();
    assert_eq!(first_parent(&repo, &commits[0]), main);
    assert_eq!(first_parent(&repo, &commits[1]), commits[0]);
    assert_eq!(first_parent(&repo, &commits[2]), commits[1]);
    assert_eq!(judged(&host), [commits[2].clone()], "one verdict, on the last commit");
    assert_manifest(&repo, &host.manifests()[0], &main, &list, &heads, &commits, true);
    assert_eq!(
        host.askings(),
        [Asking::Round(RunId(3), 1)],
        "asked by the last work's round"
    );
    for c in &each {
        assert_eq!((&c.failed, &c.held), (&None, &None));
        let handed = checked_in(&outputs(), c, "main", &words().check).expect("it hands in");
        assert_eq!(handed[0].value.as_deref(), Some("yes"));
        let first = handed[0].content.lines().next().unwrap_or_default();
        assert!(first.contains(&c.commit), "{first}");
    }
    let host = Fake::new(&main).judges(Ok(Some(Verdict::default())));
    let (again, _) = three_checked(&repo, &places, &list, host).await;
    let again: Vec<String> = again.iter().map(|c| c.commit.clone()).collect();
    assert_eq!(again, commits, "rounds given again make the same commits");
}

#[tokio::test]
async fn a_singleton_and_a_squashed_lot_keep_the_original_branch_heads() {
    let repo = Repo::new("true");
    let works = [(9, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let heads = heads(&places);
    for (count, merges) in [(1, true), (1, false), (2, false)] {
        let host = Fake::new(&main).judges(Ok(Some(Verdict::default())));
        let host = if merges { host } else { host.squashing() };
        let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
        let commits = if count == 1 {
            let one = checked(
                &repo,
                &host,
                &places[0],
                (&lots, &list[..1], list[0]),
                &repository,
                &mut Stop::never(),
            )
            .await;
            vec![one.unwrap().unwrap().commit]
        } else {
            two_checked(&repo, &host, &places, (&lots, &list), &repository)
                .await
                .map(|c| c.commit)
                .to_vec()
        };
        let recorded = host.manifests();
        assert_eq!(recorded.len(), 1);
        assert_manifest(&repo, &recorded[0], &main, &list[..count], &heads, &commits, merges);
    }
}

// Where what fails on the lot's last commit fails on main as well, every work of the lot is held and none writes what
// failed. Fails where a work is failed for a red the lot did not make, or a work before the last passes.
#[tokio::test]
async fn a_lot_whose_failure_fails_on_main_too_holds_every_work() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let held = Verdict {
        held: Some("the test fails on main too".to_string()),
        ..Verdict::default()
    };
    let host = Fake::new(&main).judges(Ok(Some(held)));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
    );
    for c in [one, two] {
        let c = c.expect("the work is checked").expect("nothing stopped it");
        assert!(c.held.is_some() && c.failed.is_none(), "{c:?}");
        let handed = checked_in(&outputs(), &c, "main", &words().check).expect("it hands in");
        let blocks: Vec<&str> = handed.iter().map(|h| h.block.as_str()).collect();
        assert_eq!(blocks, ["checked"], "no work writes what failed");
        // A held work's choice is no, saying why, and the work waits for main.
        assert_eq!(handed[0].value.as_deref(), Some("no"));
        assert!(
            handed[0].content.contains("the test fails on main too"),
            "{}",
            handed[0].content
        );
    }
}

// In a lot of four whose last commit fails and whose third is the first that fails, the host judges the last, the
// second and the third, and only the third work hands in: it fails, and what failed names its commit and the commit
// before it, which passed. The works before it fail the whole check on their last commit, so none lands, and the others
// give nothing until they are stopped, as the list is to change. Fails where a work other than the first that fails
// writes what failed, or the words name another commit.
#[tokio::test]
async fn in_a_lot_of_four_only_the_work_whose_commit_fails_first_writes_what_failed() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
        (4, "four.txt", "Four.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))))
        .completes(failing("the second fails the whole check"));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (mut s1, mut s2) = (Stop::told_by(told.clone()), Stop::told_by(told.clone()));
    let (mut s4, mut third) = (Stop::told_by(told), Stop::never());
    let red = async {
        let red = checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third,
        )
        .await;
        tell.send(true).expect("the others listen");
        red
    };
    let (one, two, red, four) = tokio::join!(
        checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        red,
        checked(&repo, &host, &places[3], (&lots, &list, list[3]), &repository, &mut s4),
    );
    for other in [one, two, four] {
        assert!(matches!(other, Ok(None)), "{other:?}");
    }
    let red = red.expect("the work is checked").expect("nothing stopped it");
    let second = first_parent(&repo, &red.commit);
    let fourth_judged = judged(&host);
    assert_eq!(
        fourth_judged.len(),
        3,
        "the last, the second and the third: {fourth_judged:?}"
    );
    assert_eq!(&fourth_judged[1], &second);
    assert_eq!(&fourth_judged[2], &red.commit);
    let handed = checked_in(&outputs(), &red, "main", &words().check).expect("it hands in");
    assert_eq!(handed[0].value.as_deref(), Some("no"));
    let what = handed
        .iter()
        .find(|h| h.block.as_str() == "check")
        .expect("it writes what failed");
    assert!(
        what.content.contains(&red.commit) && what.content.contains(&second),
        "{}",
        what.content
    );
}

// A work whose branch merges into main but not onto the commit of the work before it in its lot leaves the lot: it
// asks for no verdict, hands in its choice alone, saying why, and the work before it is checked without it. Fails where
// the work is sent back as for a conflict with main, or a verdict is asked for a lot that holds it.
#[tokio::test]
async fn a_work_that_does_not_merge_onto_the_work_before_it_leaves_the_lot_and_asks_for_no_verdict() {
    let repo = Repo::new("true");
    let works = [(1, "same.txt", "One.\n"), (2, "same.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main);
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let mut first = Stop::told_by(told);
    let mut second = Stop::never();
    let left = async {
        let left = checked(
            &repo,
            &host,
            &places[1],
            (&lots, &list, list[1]),
            &repository,
            &mut second,
        )
        .await;
        tell.send(true).expect("the first listens");
        left
    };
    let (one, left) = tokio::join!(
        checked(
            &repo,
            &host,
            &places[0],
            (&lots, &list, list[0]),
            &repository,
            &mut first
        ),
        left,
    );
    assert!(
        matches!(one, Ok(None)),
        "the first waits for the lot's verdict until the list changes: {one:?}"
    );
    let left = left.expect("the work is checked").expect("nothing stopped it");
    let lotted = left.lot.as_ref().expect("it was checked in a lot");
    assert!(lotted.left.is_some(), "{lotted:?}");
    assert_eq!(judged(&host), Vec::<String>::new(), "no verdict is asked for");
    assert!(host.manifests().is_empty());
    let handed = checked_in(&outputs(), &left, "main", &words().check).expect("it hands in");
    let blocks: Vec<&str> = handed.iter().map(|h| h.block.as_str()).collect();
    assert_eq!(blocks, ["checked"], "its choice alone");
    assert_eq!(handed[0].value.as_deref(), Some("no"));
}

/// What a loop that keeps every request it is told of, or none, was told, in order: what each round's stop said.
type Told = Vec<engine::Event>;

/// The loop the stop of a round of a work tells, which keeps every request it is asked to keep as `keeps` says, and
/// gathers what it is told, given once every sender of its channel is gone.
fn loop_of(work: WorkNumber, keeps: bool) -> (service::RoundReply, tokio::task::JoinHandle<Told>) {
    loop_after(work, keeps, None, None)
}

/// As [`loop_of`], answering a request only once `after` lets it, where given, and letting `then` go once it has.
fn loop_after(
    work: WorkNumber,
    keeps: bool,
    after: Option<Arc<Notify>>,
    then: Option<Arc<Notify>>,
) -> (service::RoundReply, tokio::task::JoinHandle<Told>) {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(work, RunId(work.0), to);
    let told = tokio::spawn(async move {
        let mut told = Vec::new();
        while let Some(message) = said.recv().await {
            match message {
                service::Message::HappenedAndKept { event, kept, .. } => {
                    told.push(event);
                    if let Some(after) = &after {
                        after.notified().await;
                    }
                    // default: a stop that no longer waits has nothing to be told.
                    let _ = kept.send(keeps);
                    if let Some(then) = &then {
                        then.notify_one();
                    }
                }
                service::Message::Happened { event, .. } => told.push(event),
                _ => {}
            }
        }
        told
    });
    (reply, told)
}

/// Merges the work at this place in the lot the list makes, as its round of the merge does, its stop telling `reply`.
async fn merged(
    host: &impl Host,
    place: &git::Place,
    lot: (&lot::Lots, &[WorkNumber], WorkNumber),
    checked: &str,
    repository: &Mutex<()>,
    stop: &mut Stop,
) -> Result<Option<String>, NotMerged> {
    let (lots, list, work) = lot;
    let in_lot = lots
        .place(lot::Act::Merge, Some(list), work)
        .expect("the work is in a lot of more than one");
    let words = words();
    merge_in_lot(
        host,
        &branch_of(place, work),
        checked,
        repository,
        (&in_lot, &words.merge.lot),
        &|| {},
        stop,
    )
    .await
}

/// The pushes the host was asked to make, each the commits it lands.
fn pushes(host: &Fake) -> Vec<Vec<String>> {
    (host.asked().into_iter())
        .filter_map(|asked| match asked {
            Asked::Land(commits) => Some(commits),
            _ => None,
        })
        .collect()
}

fn sent(work: WorkNumber, checked: &str) -> engine::Event {
    engine::Event::MergeSent {
        pull: work.0,
        checked: checked.to_string(),
    }
}

fn settled(work: WorkNumber, checked: &str, landed: bool) -> engine::Event {
    engine::Event::MergeSettled {
        pull: work.0,
        checked: checked.to_string(),
        landed,
    }
}

// A lot of two lands by one push of both commits, each work's request kept before it and settled after it as landed,
// in its own records; rounds given again once main holds the commits find them landed and push nothing more. Fails
// where each work pushes on its own, a request is kept after the push, or a round given again pushes again.
#[tokio::test]
async fn a_lot_of_two_lands_by_one_push_each_request_kept_before_it_and_settled_after_it() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let (c1, c2) = ("c1".to_string(), "c2".to_string());
    let host = Arc::new(Fake::new(&main));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let ((r1, t1), (r2, t2)) = (loop_of(list[0], true), loop_of(list[1], true));
    let (mut s1, mut s2) = (Stop::never().hosting(r1.hosting()), Stop::never().hosting(r2.hosting()));
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );
    assert_eq!(
        (one.expect("it lands"), two.expect("it lands")),
        (Some(c1.clone()), Some(c2.clone()))
    );
    assert_eq!(pushes(&host), [vec![c1.clone(), c2.clone()]], "one push of both");
    drop((s1, s2, r1, r2));
    let (told1, told2) = (t1.await.expect("the loop ends"), t2.await.expect("the loop ends"));
    assert_eq!(told1, [sent(list[0], &c1), settled(list[0], &c1, true)]);
    assert_eq!(told2, [sent(list[1], &c2), settled(list[1], &c2, true)]);
    // Given again, main at the last commit: each finds its commit landed. The fake host's main holds only its head, so
    // the first work is given main at its own commit, as a host that holds main's line finds it.
    host.moves(&c2);
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let lots = lot::Lots::default();
    let again = merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2).await;
    assert_eq!(again.expect("it is found landed"), Some(c2.clone()));
    host.moves(&c1);
    let again = merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1).await;
    assert_eq!(again.expect("it is found landed"), Some(c1.clone()));
    assert_eq!(pushes(&host).len(), 1, "no second push");
}

// Where the one push is refused, as where main moved since the check, no work of the lot lands: each request kept is
// settled as not landed, and each work's merge fails. Fails where a work is taken as merged by a push that took
// nothing, or a request is left with no answer.
#[tokio::test]
async fn a_push_refused_lands_no_work_and_settles_each_request_as_not_landed() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let (c1, c2) = ("c1".to_string(), "c2".to_string());
    let refused = Pushed::Refused("main moved".to_string());
    let host = Arc::new(Fake::new(&main).pushes(Ok(refused)));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let ((r1, t1), (r2, t2)) = (loop_of(list[0], true), loop_of(list[1], true));
    let (mut s1, mut s2) = (Stop::never().hosting(r1.hosting()), Stop::never().hosting(r2.hosting()));
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );
    assert!(one.is_err() && two.is_err(), "{one:?} {two:?}");
    assert_eq!(pushes(&host), [vec![c1.clone(), c2.clone()]], "one push, refused");
    drop((s1, s2, r1, r2));
    let (told1, told2) = (t1.await.expect("the loop ends"), t2.await.expect("the loop ends"));
    assert_eq!(told1, [sent(list[0], &c1), settled(list[0], &c1, false)]);
    assert_eq!(told2, [sent(list[1], &c2), settled(list[1], &c2, false)]);
}

// Where the engine does not keep one work's request, no push is made and the request kept for the push is settled as
// not landed; a round stopped while it waits for the others keeps no request. Fails where a push is made with a request
// unkept, where a kept request is left with no answer, or where a stopped round keeps one.
#[tokio::test]
async fn a_request_not_kept_makes_no_push_and_each_kept_is_settled_and_a_round_stopped_waiting_keeps_none() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let (c1, c2) = ("c1".to_string(), "c2".to_string());
    let host = Arc::new(Fake::new(&main));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    // The second work's request is answered only once the first's is kept, so that the first has kept its own.
    let first_kept = Arc::new(Notify::new());
    let (r1, t1) = loop_after(list[0], true, None, Some(first_kept.clone()));
    let (r2, t2) = loop_after(list[1], false, Some(first_kept), None);
    let (mut s1, mut s2) = (Stop::never().hosting(r1.hosting()), Stop::never().hosting(r2.hosting()));
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );
    assert!(matches!(one, Err(NotMerged::Failed(_))), "{one:?}");
    assert!(matches!(two, Err(NotMerged::Failed(_))), "{two:?}");
    assert_eq!(pushes(&host), Vec::<Vec<String>>::new(), "no push");
    drop((s1, s2, r1, r2));
    let (told1, told2) = (t1.await.expect("the loop ends"), t2.await.expect("the loop ends"));
    assert_eq!(told1, [sent(list[0], &c1), settled(list[0], &c1, false)]);
    assert_eq!(
        told2,
        [sent(list[1], &c2)],
        "the engine did not keep it, and it was not sent"
    );
    // A round stopped while it waits for the other works keeps nothing.
    let lots = lot::Lots::default();
    let (r1, t1) = loop_of(list[0], true);
    let (tell, told) = watch::channel(false);
    let mut s1 = Stop::told_by(told).hosting(r1.hosting());
    let stopping = async {
        tokio::task::yield_now().await;
        tell.send(true).expect("the round listens");
    };
    let (waited, ()) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        stopping,
    );
    assert!(matches!(waited, Ok(None)), "{waited:?}");
    drop((s1, r1));
    assert_eq!(t1.await.expect("the loop ends"), Told::new(), "no request kept");
}

// Where the host holds one work's merge as it is made ready, the round of the lot that waits for it ends held with the
// same hindrance, counted as no failure, its words naming the work held, though the held round ended before the other
// came to wait, as it does here. Fails where the waiting round waits on with no bound, which is what a hold kept only
// while the held round lasts gives, or ends with a failure that counts.
#[tokio::test]
async fn a_merge_the_host_holds_holds_the_round_of_the_lot_that_waits_for_it() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let hindered = Failed::held("GitHub is limiting requests", decide::Obstacle::Limit, None);
    let host = Arc::new(Fake::new(&main));
    host.unready(NotMerged::Failed(hindered.clone()));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), "c1", &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), "c2", &repository, &mut s2),
    );
    let failures = [one, two].map(|merged| match merged {
        Err(NotMerged::Failed(failed)) => failed,
        other => panic!("not held: {other:?}"),
    });
    for failed in &failures {
        assert_eq!(failed.kind, Some(decide::run::Failure::Held), "{failed:?}");
        assert_eq!(failed.hindrance, hindered.hindrance);
    }
    let names_held = |failed: &Failed| list.iter().any(|work| failed.why.contains(&work.to_string()));
    assert!(
        failures.iter().any(names_held),
        "the round that waited names the work held: {failures:?}"
    );
    assert_eq!(pushes(&host), Vec::<Vec<String>>::new());
}

// The clock of a round stops while it waits for the other works of its lot: the time it ran is its own steps', and
// the time it waited is kept apart, as its limit and the history of its cell read them. Fails where the wait is taken
// as the round's own time, which would stop at its line a round whose lot is slow.
#[tokio::test(start_paused = true)]
async fn a_rounds_clock_does_not_run_while_it_waits_for_its_lot() {
    let stop = Stop::never();
    let clock = stop.clock();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    stop.waiting(tokio::time::sleep(std::time::Duration::from_secs(60)))
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    assert_eq!(clock.run(), std::time::Duration::from_millis(500));
    assert_eq!(clock.waited_ms(), 60_000);
}

// Where one work's merge round fails in passing as it makes its merge ready, the round of the other work waits for that
// work's next round, after the engine's wait before a try, its clock not running meanwhile, and both land by one push.
// Fails where the waiting round fails with the other's, where the lot lands without the work whose round failed, or
// where the wait is taken as the waiting round's own time.
#[tokio::test]
async fn a_round_waits_through_another_works_round_that_failed_in_passing_and_both_land() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    // The clock is stopped once git has made the works, so that the wait before a try passes at once; the fake host runs
    // no git, which a stopped clock would time out.
    tokio::time::pause();
    let (c1, c2) = ("c1".to_string(), "c2".to_string());
    let host = Arc::new(Fake::new(&main));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let mut waiting = Stop::never();
    let clock = waiting.clock();
    let first = async {
        // The second work's round makes its merge ready and waits before the first's round tries.
        tokio::task::yield_now().await;
        host.unready(NotMerged::Failed(Failed::passing("GitHub answered 502")));
        let mut tried = Stop::never();
        let failed = merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut tried).await;
        // The engine waits ten seconds before it tries a round that failed in passing again.
        tokio::time::sleep(Duration::from_secs(10)).await;
        let mut again = Stop::never();
        let landed = merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut again).await;
        (failed, landed)
    };
    let (second, (failed, landed)) = tokio::join!(
        merged(
            &host,
            &places[1],
            (&lots, &list, list[1]),
            &c2,
            &repository,
            &mut waiting
        ),
        first,
    );
    assert!(matches!(failed, Err(NotMerged::Failed(_))), "{failed:?}");
    assert_eq!(
        (landed.expect("it lands"), second.expect("it lands")),
        (Some(c1.clone()), Some(c2.clone()))
    );
    assert_eq!(pushes(&host), [vec![c1, c2]], "one push of both");
    assert!(clock.waited_ms() >= 10_000, "{}", clock.waited_ms());
    assert!(clock.run() < Duration::from_secs(1), "{:?}", clock.run());
}

// The clock of each round of a lot's merge stands still while the repository is held by another act: as the rounds make
// their merges ready, and as the lot's last round waits to push, which the other round waits through. Fails where a wait
// for the repository, a round's own or that of the round that pushes for it, is taken as the round's own time.
#[tokio::test]
async fn the_clocks_of_a_lots_merge_rounds_do_not_run_while_the_repository_is_held() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    // The clock is stopped once git has made the works; the fake host runs no git, which a stopped clock would time out.
    tokio::time::pause();
    let (c1, c2) = ("c1".to_string(), "c2".to_string());
    let host = Arc::new(Fake::new(&main));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut one, mut two) = (Stop::never(), Stop::never());
    let clocks = [one.clock(), two.clock()];
    let wait = Duration::from_secs(600);
    let held = repository.lock().await;
    let other = async {
        // The other act asks for the repository again behind both rounds, so that it holds it before the push.
        let again = repository.lock();
        tokio::pin!(again);
        tokio::select! {
            biased;
            _ = &mut again => panic!("the repository was free"),
            () = tokio::time::sleep(wait) => {}
        }
        drop(held);
        let held = again.await;
        tokio::time::sleep(wait).await;
        assert_eq!(
            pushes(&host),
            Vec::<Vec<String>>::new(),
            "the push waits for the repository"
        );
        drop(held);
    };
    let (first, second, ()) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut one),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut two),
        other,
    );
    assert_eq!(
        (first.expect("it lands"), second.expect("it lands")),
        (Some(c1.clone()), Some(c2.clone()))
    );
    assert_eq!(pushes(&host), [vec![c1, c2]], "one push of both");
    for clock in clocks {
        assert!(clock.run() < Duration::from_secs(1), "{:?}", clock.run());
        assert!(clock.waited_ms() >= 1_200_000, "{}", clock.waited_ms());
    }
}

// The limit of a round judges its own time: a round that waits for its lot past its line is not stopped, and one whose
// own step does not end is stopped at the line, as before there were lots. Fails where the wait counts toward the
// limit, or where a step that does not end is no longer stopped.
#[tokio::test(start_paused = true)]
async fn a_rounds_limit_passes_over_its_wait_for_its_lot_and_stops_a_step_of_its_own_that_does_not_end() {
    let line = (Duration::from_secs(60), 0);
    let stop = Stop::never();
    let waits = async {
        stop.waiting(tokio::time::sleep(Duration::from_secs(600))).await;
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok(Done::Stopped)
    };
    let waited = within(waits, &stop.clock(), line, "merge").await;
    assert!(
        matches!(waited, Ok(Done::Stopped)),
        "the round that waited ends as it did"
    );
    let stop = Stop::never();
    let began = tokio::time::Instant::now();
    let stuck = async {
        tokio::time::sleep(Duration::from_secs(600)).await;
        Ok(Done::Stopped)
    };
    let Err(failed) = within(stuck, &stop.clock(), line, "merge").await else {
        panic!("a step that does not end is stopped");
    };
    assert_eq!(failed.kind, Some(decide::run::Failure::Passing), "{failed:?}");
    assert!(
        failed.why.starts_with("the merge did not end within 60 seconds"),
        "{}",
        failed.why
    );
    assert_eq!(began.elapsed(), Duration::from_secs(60), "stopped at its line");
}

// With the local host a lot of two, checked together, lands by one fast-forward of main to the second work's commit,
// which is made on the first's: main moves once, and each work's merge gives its own commit. Fails where each work
// moves main on its own, or where the second commit is not made on the first.
#[tokio::test]
async fn with_the_local_host_a_lot_of_two_lands_by_one_fast_forward_of_main() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let host = repo.local();
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
    );
    let [c1, c2] = [one, two].map(|c| c.expect("the work is checked").expect("nothing stopped it").commit);
    let moves = || {
        run(&repo.project.repo, &["reflog", "--format=%H", "main"])
            .lines()
            .count()
    };
    let before = moves();
    let lots = lot::Lots::default();
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );
    assert_eq!(
        (one.expect("it lands"), two.expect("it lands")),
        (Some(c1.clone()), Some(c2.clone()))
    );
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), c2);
    assert_eq!((first_parent(&repo, &c2), first_parent(&repo, &c1)), (c1, main));
    assert_eq!(moves(), before + 1, "main moved once");
}

// Each work of a lot and main add a line at the top of a file merged by `union`: in the commits the check makes, a
// later work's line stands above those of the works before it, and theirs above main's, and each commit's first parent
// is still the one before it. Fails where a merge takes main, or the work before, as its first side.
#[tokio::test]
async fn a_lot_puts_each_later_works_line_above_those_before_it_in_a_union_merged_file() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    commit(dir, ".gitattributes", "log.md merge=union\n");
    commit(dir, "log.md", "Old.\n");
    let works = [(1, "log.md", "One.\nOld.\n"), (2, "log.md", "Two.\nOld.\n")];
    let (list, places, _) = started(&repo, &works).await;
    let main = commit(dir, "log.md", "Main.\nOld.\n");
    let host = repo.local();
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let [c1, c2] = two_checked(&repo, &host, &places, (&lots, &list), &repository)
        .await
        .map(|checked| checked.commit);
    assert_eq!(run(dir, &["show", &format!("{c1}:log.md")]), "One.\nMain.\nOld.");
    assert_eq!(run(dir, &["show", &format!("{c2}:log.md")]), "Two.\nOne.\nMain.\nOld.");
    assert_eq!((first_parent(&repo, &c2), first_parent(&repo, &c1)), (c1, main));
}

/// Makes the commit a local check would hand to the merge, with the preceding commit as its first parent.
async fn local_commit_to_land(repo: &Repo, host: &Local, branch: &Branch<'_>, parent: &str) -> String {
    let head = run(&repo.project.repo, &["rev-parse", &branch.place.reference()]);
    let git::Merged::Clean(tree) = git::merge_of(&repo.project, parent, &head).await.unwrap() else {
        panic!("the work merges onto the preceding commit");
    };
    let landing = host.landing(branch, parent, &head, &mut Stop::never()).await.unwrap();
    git::land(&repo.project, branch.place, (parent, &head, &tree), &landing, AT)
        .await
        .unwrap()
}

#[tokio::test]
async fn the_local_host_leaves_a_whole_lot_unmerged_if_it_would_overwrite_an_ignored_file() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let host = repo.local();
    let c1 = local_commit_to_land(&repo, &host, &branch_of(&places[0], list[0]), &main).await;
    let c2 = local_commit_to_land(&repo, &host, &branch_of(&places[1], list[1]), &c1).await;
    let dir = &repo.project.repo;
    write_ignored(dir, "two.txt", "Mine.\n");

    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );

    assert_eq!(std::fs::read_to_string(dir.join("two.txt")).unwrap(), "Mine.\n");
    assert_eq!(run(dir, &["rev-parse", "main"]), main);
    assert!(!dir.join("one.txt").exists(), "no part of the lot landed");
    assert_eq!(run(dir, &["status", "--porcelain", "--untracked-files=no"]), "");
    for result in [one, two] {
        let Err(NotMerged::Failed(failed)) = result else {
            panic!("neither work lands: {result:?}");
        };
        assert!(
            failed.why.contains("two.txt") && failed.why.contains("untracked"),
            "{failed}"
        );
    }
}

/// A lot of two works landed by the local host in `repo`, once `before_landing` has been run in the repository's directory
/// with the lot's commits made: the repository, main before, the lot's commits, what each work's merge gave and what the
/// checkout held just before the landing. No branch but main is moved by it.
async fn lot_in(
    repo: Repo,
    before_landing: impl FnOnce(&std::path::Path),
) -> (
    Repo,
    String,
    [String; 2],
    [Result<Option<String>, NotMerged>; 2],
    String,
) {
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let host = repo.local();
    let c1 = local_commit_to_land(&repo, &host, &branch_of(&places[0], list[0]), &main).await;
    let c2 = local_commit_to_land(&repo, &host, &branch_of(&places[1], list[1]), &c1).await;
    let dir = &repo.project.repo;
    before_landing(dir);
    let (before, others) = (checkout_state(dir), other_branches(dir));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        merged(&host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1),
        merged(&host, &places[1], (&lots, &list, list[1]), &c2, &repository, &mut s2),
    );
    assert_eq!(other_branches(dir), others, "no branch but main is moved");
    (repo, main, [c1, c2], [one, two], before)
}

/// A lot of two works landed by the local host, in a repository whose setting `config` is set and where a file the owner
/// ignores is at `ignored`, as [`lot_in`] gives it.
async fn lot_landed(
    config: (&str, &str),
    ignored: Option<&str>,
) -> (
    Repo,
    String,
    [String; 2],
    [Result<Option<String>, NotMerged>; 2],
    String,
) {
    lot_in(Repo::new("true"), |dir| {
        run(dir, &["config", config.0, config.1]);
        if let Some(file) = ignored {
            write_ignored(dir, file, "Mine.\n");
        }
    })
    .await
}

/// A lot landed by the local host where the repository's setting `key` is `value`: it lands as its last commit, main
/// moving to it as it is, which `merge --ff-only` does not under `-s subtree` or `-s ours`.
async fn lot_lands_as_its_last_commit_under(key: &str, value: &str) {
    let (repo, _, [c1, c2], results, _) = lot_landed((key, value), None).await;
    let dir = &repo.project.repo;
    assert_eq!(
        results.map(|result| result.ok().flatten()),
        [Some(c1), Some(c2.clone())],
        "{key}={value}"
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), c2, "{key}={value}");
    assert_eq!(run(dir, &["rev-parse", "HEAD"]), c2, "{key}={value}");
    assert_eq!(std::fs::read_to_string(dir.join("two.txt")).unwrap(), "Two.\n");
    assert_eq!(run(dir, &["status", "--porcelain"]), "");
}

// Each fails where main is at another commit than the lot's last.
#[tokio::test]
async fn with_the_local_host_a_lot_lands_as_its_last_commit_under_a_subtree_option_of_the_main_branch() {
    lot_lands_as_its_last_commit_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn with_the_local_host_a_lot_lands_as_its_last_commit_under_a_subtree_two_head_strategy() {
    lot_lands_as_its_last_commit_under("pull.twohead", "subtree").await;
}

#[tokio::test]
async fn with_the_local_host_a_lot_lands_as_its_last_commit_under_an_ours_option_of_the_main_branch() {
    lot_lands_as_its_last_commit_under("branch.main.mergeOptions", "-s ours").await;
}

/// A lot landed where the repository's setting `key` is `value` and an ignored file is in the way of its last commit: no
/// commit of the lot lands, and the file stays.
async fn lot_stays_unmerged_under(key: &str, value: &str) {
    let (repo, main, _, results, before) = lot_landed((key, value), Some("two.txt")).await;
    let dir = &repo.project.repo;
    for result in results {
        let Err(NotMerged::Failed(failed)) = result else {
            panic!("neither work lands: {key}={value}: {result:?}");
        };
        assert!(
            failed.why.contains("two.txt") && failed.why.contains("untracked"),
            "{key}={value}: {failed}"
        );
    }
    assert_eq!(checkout_state(dir), before, "{key}={value}");
    assert_eq!(
        std::fs::read_to_string(dir.join("two.txt")).unwrap(),
        "Mine.\n",
        "{key}={value}"
    );
    assert_eq!(run(dir, &["rev-parse", "main"]), main, "{key}={value}");
    assert!(
        !dir.join("one.txt").exists(),
        "no part of the lot landed: {key}={value}"
    );
}

// An ignored file in the way of any commit of the lot leaves the whole lot unmerged whatever strategy the repository's
// settings name. Each fails where the file is overwritten, which `-s subtree` does under `merge --ff-only`.
#[tokio::test]
async fn with_the_local_host_an_ignored_file_leaves_a_lot_unmerged_under_a_subtree_option_of_the_main_branch() {
    lot_stays_unmerged_under("branch.main.mergeOptions", "-s subtree").await;
}

#[tokio::test]
async fn with_the_local_host_an_ignored_file_leaves_a_lot_unmerged_under_a_subtree_two_head_strategy() {
    lot_stays_unmerged_under("pull.twohead", "subtree").await;
}

// `-s ours` makes Git merge, with the tree of main, where the lot's last commit adds a file an ignored file is in the way
// of: main moves to that merge and the lot's changes are lost with no file touched. Fails where main moves.
#[tokio::test]
async fn with_the_local_host_an_ignored_file_leaves_a_lot_unmerged_under_an_ours_option_of_the_main_branch() {
    lot_stays_unmerged_under("branch.main.mergeOptions", "-s ours").await;
}

/// Checks the two works of a lot together, in the order of the list, with the host: what each check gave.
async fn two_checked(
    repo: &Repo,
    host: &impl Host,
    places: &[git::Place],
    (lots, list): (&lot::Lots, &[WorkNumber]),
    repository: &Mutex<()>,
) -> [Checked; 2] {
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let (one, two) = tokio::join!(
        checked(repo, host, &places[0], (lots, list, list[0]), repository, &mut s1),
        checked(repo, host, &places[1], (lots, list, list[1]), repository, &mut s2),
    );
    [one, two].map(|c| c.expect("the work is checked").expect("nothing stopped it"))
}

// Where main moved after a lot of two was checked, as the first work's merge finds it, the merge of the second, which
// waits for the first's, ends as moved too; and the same list checked again, while a merge of the lot begun as the check
// before ended still holds what its rounds share, makes its first commit on main's new head and asks the host for a new
// verdict.
// Fails where the check made again reads the main, the commits or the verdict of the check before it, or where the
// waiting merge waits on for a merge that is not tried again before its check.
#[tokio::test]
async fn a_lot_checked_again_after_main_moved_is_made_on_the_new_main_and_the_merge_that_waited_ends_as_moved() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let passes = || Ok(Some(Verdict::default()));
    let host = Arc::new(Fake::new(&main).judges(passes()).judges(passes()));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    // The second work's merge begins while the rounds of its check are still under way, and holds from then on what the
    // rounds of its merge share.
    let merging = lots.place(lot::Act::Merge, Some(list.as_slice()), list[1]);
    let [c1, c2] = two_checked(&repo, &*host, &places, (&lots, &list), &repository)
        .await
        .map(|c| c.commit);
    // Main moves on, by a commit of another's.
    let moved = commit(&repo.project.repo, "other.txt", "Other.\n");
    host.moves(&moved);
    let mut waiting = Stop::never();
    let first = async {
        // The second work's merge is made ready and waits for the first's, which finds main moved.
        tokio::task::yield_now().await;
        host.unready(NotMerged::Moved {
            main: moved.clone(),
            checked: c1.clone(),
        });
        let mut s1 = Stop::never();
        let refused = merged(&*host, &places[0], (&lots, &list, list[0]), &c1, &repository, &mut s1).await;
        assert!(matches!(refused, Err(NotMerged::Moved { .. })), "{refused:?}");
        let again = two_checked(&repo, &*host, &places, (&lots, &list), &repository).await;
        assert_eq!(first_parent(&repo, &again[0].commit), moved, "made on main's new head");
        assert_eq!(first_parent(&repo, &again[1].commit), again[0].commit);
        assert_eq!(judged(&host), [c2.clone(), again[1].commit.clone()], "a new verdict");
        let commits = again.map(|c| c.commit);
        assert_manifest(
            &repo,
            &host.manifests()[1],
            &moved,
            &list,
            &heads(&places),
            &commits,
            true,
        );
    };
    let (second, ()) = tokio::join!(
        merged(
            &*host,
            &places[1],
            (&lots, &list, list[1]),
            &c2,
            &repository,
            &mut waiting
        ),
        first,
    );
    assert!(
        matches!(&second, Err(NotMerged::Moved { main, checked }) if *main == moved && *checked == c2),
        "{second:?}"
    );
    assert_eq!(pushes(&host), Vec::<Vec<String>>::new(), "nothing landed");
    drop(merging);
}

// The host as the act of a round reaches it gives the whole check on a lot's last commit to the host's own `verdict`, not
// only to its `judge`, and tells the round once the host has answered it. Fails where the wrapper forwards `judge` alone,
// so that a host that makes a record of the whole check (GitHub's does) is never asked for it.
#[tokio::test]
async fn the_host_of_a_round_is_asked_for_the_verdict_by_the_whole_check_through_its_own_verdict() {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let teller = service::RoundReply::new(WorkNumber(1), RunId(1), to).teller();
    let fake = Arc::new(Fake::new("m").judges(Ok(Some(Verdict::default()))));
    let host = Answering::new(fake.clone(), teller);
    let place = git::Place {
        branch: "w/1".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let entry = LotEntry {
        work: 1,
        item: 101,
        head: "h1".to_string(),
        commit: "c1".to_string(),
    };
    crate::host::lot_verdict(
        &host,
        &branch_of(&place, WorkNumber(1)),
        &[entry],
        "m",
        (Asking::Round(RunId(1), 1), &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
    .expect("the host judges")
    .expect("not stopped");
    assert_eq!(fake.whole_verdicts(), 1);
    assert!(said.try_recv().is_ok(), "the round was told the host answered");
}

// The host as the act of a round reaches it asks its host to judge the works before a lot's first failing one, and tells
// the round once that is answered. Fails where the wrapper does not forward it, so that GitHub's host is never asked.
#[tokio::test]
async fn the_host_of_a_round_is_asked_to_judge_the_works_before_the_failing_one() {
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let teller = service::RoundReply::new(WorkNumber(1), RunId(1), to).teller();
    let fake = Arc::new(Fake::new("m").completes(Verdict::default()));
    let host = Answering::new(fake.clone(), teller);
    let place = git::Place {
        branch: "w/1".to_string(),
        dir: std::path::PathBuf::from("/nowhere"),
    };
    let entries = [LotEntry {
        work: 1,
        item: 101,
        head: "h1".to_string(),
        commit: "c1".to_string(),
    }];
    let last = failing("the last fails");
    let before = Verdict::default();
    let asking = Asking::Round(RunId(1), 1);
    let found = Found {
        last: &last,
        before: &before,
        searched: (WorkNumber(2), asking),
    };
    host.complete(
        &branch_of(&place, WorkNumber(1)),
        Manifest::new("m", &entries).expect("a lot of one"),
        &host.check_settings(),
        found,
        asking,
        &Mutex::new(()),
        &mut Stop::never(),
    )
    .await
    .expect("the host answers");
    assert_eq!(fake.asked(), [Asked::Complete("c1".to_string(), 1, asking)]);
    assert!(said.try_recv().is_ok(), "the round was told the host answered");
}

// The host as the act of a round reaches it, and a host shared, judge together where the host behind them does. Fails
// where a wrapper does not forward it, so that GitHub's host is asked for one commit of a search at a time.
#[tokio::test]
async fn the_host_of_a_round_judges_together_where_its_host_does() {
    let (to, _said) = tokio::sync::mpsc::unbounded_channel();
    let teller = service::RoundReply::new(WorkNumber(1), RunId(1), to).teller();
    let fake = Arc::new(Fake::new("m").together());
    assert!(fake.judges_together(), "shared");
    assert!(Answering::new(fake, teller).judges_together(), "in a round");
    assert!(!Fake::new("m").judges_together());
}

// The steps the full workflows ran over their budget are one observation, handed in by the lot's last work, whose run it
// was, and it names the works of the lot, since the run was on the last commit and cannot say which of them made the
// step slow; the work before it hands in none. Fails where the work before the last hands it in too, or where the lot's
// works are left out of it.
#[tokio::test]
async fn a_lots_last_work_hands_in_the_steps_over_their_budget_once_and_names_the_works_of_the_lot() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let over = Verdict {
        budgets: crate::host::Budgets {
            over: vec!["- the step `cargo` is over".to_string()],
            unmatched: Vec::new(),
        },
        ..Verdict::default()
    };
    let host = Fake::new(&main).judges(Ok(Some(over)));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let each = two_checked(&repo, &host, &places, (&lots, &list), &repository).await;
    assert!(each[0].observations.is_empty(), "{:?}", each[0].observations);
    let said = &each[1].observations;
    assert_eq!(said.len(), 1, "{said:?}");
    let works = each[1]
        .lot
        .as_ref()
        .expect("the last work was checked in a lot")
        .works
        .clone();
    assert!(
        said[0].contains(&format!("on the commit {}", each[1].commit))
            && said[0].contains("\n- the step `cargo` is over\n"),
        "{said:?}"
    );
    assert!(
        said[0].ends_with(&format!(
            "The full workflows ran on the last commit of a lot of the works {works}, so any of them may have made it."
        )),
        "{said:?}"
    );
}

/// The places of a lot's merge rounds that land the works of `together`, each telling the rounds of the check of `list`
/// once it knows the merge is on main, as the merge's act does: the merge of the work at this place in `together`.
async fn merged_before_red(
    host: &impl Host,
    place: &git::Place,
    (lots, list, together, at): (&lot::Lots, &[WorkNumber], &[WorkNumber], usize),
    checked: &str,
    repository: &Mutex<()>,
) -> Result<Option<String>, NotMerged> {
    let work = together[at];
    let landed = lots.landing_of(Some(list), work);
    let mut stop = Stop::never();
    let branch = branch_of(place, work);
    match lots.place(lot::Act::Merge, Some(together), work) {
        Some(in_lot) => {
            let words = words();
            let lot = (&in_lot, &words.merge.lot);
            merge_in_lot(host, &branch, checked, repository, lot, &landed, &mut stop).await
        }
        None => merge(host, &branch, Some(checked), repository, &landed, &mut stop)
            .await
            .map(Some),
    }
}

/// The verdicts on a lot's lots kept of each work, as its stop told them.
fn lot_checks(told: &[engine::Event]) -> Vec<(Vec<u64>, String, String, work::LotOutcome)> {
    (told.iter())
        .filter_map(|event| match event {
            engine::Event::LotChecked { check } => Some((
                check.works.clone(),
                check.commit.clone(),
                check.judged.clone(),
                check.outcome,
            )),
            _ => None,
        })
        .collect()
}

/// A verdict that observed this.
/// The verdict with a flaky test observed, a step over its budget and a budget that matches no step, which every run of
/// the project's workflows finds alike.
fn observing(mut verdict: Verdict, observed: &str) -> Verdict {
    verdict.observations = vec![observed.to_string()];
    verdict.budgets = crate::host::Budgets {
        over: vec![format!("- a step, {observed}")],
        unmatched: vec!["- a budget for no step".to_string()],
    };
    verdict
}

/// The one observation of these that holds `marker`.
fn the_one<'a>(observations: &'a [String], marker: &str) -> &'a str {
    let holding: Vec<&String> = observations.iter().filter(|said| said.contains(marker)).collect();
    assert_eq!(holding.len(), 1, "{marker}: {observations:?}");
    holding[0]
}

/// The flaky tests among these observations, each as often as it is handed in.
fn flaky(observations: &[String]) -> Vec<&str> {
    let flaky = observations.iter().filter(|said| said.starts_with("flaky"));
    flaky.map(String::as_str).collect()
}

// In a lot of four whose third work's commit is the first that fails, the two before it pass, each kept as checked in a
// lot of those two on the second's commit, which the second's round asked the host to judge. The third hands in only
// once both merges are on main, landed by one push of the commits the check made, and the fourth waits for its new
// list. A flaky test of the lot's last commit is observed by the third and one of the two works' last commit by the
// second, each once. Fails where a work before the failing one is left to be checked again, where the failing one hands
// in while a merge is not on main, which would list the lot anew and stop it, or where an observation is lost.
#[tokio::test]
async fn the_works_before_the_first_failing_one_land_and_the_failing_one_hands_in_once_they_are_on_main() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
        (4, "four.txt", "Four.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(observing(failing("the last fails"), "flaky on the last"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))))
        .completes(observing(Verdict::default(), "flaky on the second"));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (r1, t1) = loop_of(list[0], true);
    let (r2, t2) = loop_of(list[1], true);
    let mut s1 = Stop::never().hosting(r1.hosting());
    let mut s2 = Stop::never().hosting(r2.hosting());
    let (mut third, mut s4) = (Stop::never(), Stop::told_by(told));
    let order = std::sync::Mutex::new(Vec::new());
    let lands = async {
        let (one, two) = tokio::join!(
            checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
            checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        );
        let [one, two] = [one, two].map(|c| c.expect("the work is checked").expect("nothing stopped it"));
        let together = &list[..2];
        let (first, second) = tokio::join!(
            merged_before_red(&host, &places[0], (&lots, &list, together, 0), &one.commit, &repository),
            merged_before_red(&host, &places[1], (&lots, &list, together, 1), &two.commit, &repository),
        );
        first.expect("the first lands");
        second.expect("the second lands");
        order.lock().unwrap().push("landed");
        (one, two)
    };
    let red = async {
        let red = checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third,
        )
        .await;
        order.lock().unwrap().push("handed in");
        tell.send(true).expect("the fourth listens");
        red.expect("the work is checked").expect("nothing stopped it")
    };
    let ((one, two), red, four) = tokio::join!(
        lands,
        red,
        checked(&repo, &host, &places[3], (&lots, &list, list[3]), &repository, &mut s4),
    );
    assert!(matches!(four, Ok(None)), "{four:?}");
    assert_eq!(*order.lock().unwrap(), ["landed", "handed in"]);
    assert_eq!(pushes(&host), [vec![one.commit.clone(), two.commit.clone()]]);
    let completed: Vec<Asked> = (host.asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Complete(..)))
        .collect();
    assert_eq!(
        completed,
        [Asked::Complete(two.commit.clone(), 2, Asking::Round(RunId(2), 1))]
    );
    for checked in [&one, &two] {
        assert_eq!((&checked.failed, &checked.held), (&None, &None));
        let handed = checked_in(&outputs(), checked, "main", &words().check).expect("it hands in");
        assert_eq!(handed[0].value.as_deref(), Some("yes"));
        assert!(handed[0].content.contains("W1, W2"), "{}", handed[0].content);
        assert!(!handed[0].content.contains("W3"), "{}", handed[0].content);
    }
    assert!(red.failed.is_some(), "{red:?}");
    assert_eq!(one.observations, Vec::<String>::new());
    assert_eq!(flaky(&two.observations), ["flaky on the second"]);
    assert_eq!(flaky(&red.observations), ["flaky on the last"]);
    // Each step over its budget is said with the commit its run judged and the works on that commit.
    let over = the_one(&two.observations, "- a step, flaky on the second");
    assert!(over.contains(&two.commit) && over.contains("W1, W2"), "{over}");
    assert!(!over.contains("W3"), "{over}");
    let over = the_one(&red.observations, "- a step, flaky on the last");
    let last = &judged(&host)[0];
    assert!(
        over.contains(last.as_str()) && over.contains("W1, W2, W3, W4"),
        "{over}"
    );
    assert!(!over.contains(&red.commit), "{over}");
    the_one(&two.observations, "- a budget for no step");
    the_one(&red.observations, "- a budget for no step");
    drop((s1, s2, r1, r2));
    for (told, commit) in [(t1, &one.commit), (t2, &two.commit)] {
        let kept = lot_checks(&told.await.expect("the loop ends"));
        let passed = work::LotOutcome::Passed;
        assert_eq!(kept, [(vec![1, 2], commit.clone(), two.commit.clone(), passed)]);
    }
}

// The failing work's round says its share of the verdict as soon as the verdict names it, while the works before it are
// still being completed: the walk reads that share to let a message to that work wait, as a stopped round would list
// the lot anew and have those works checked again. Fails where the share is said only once they are completed.
#[tokio::test]
async fn the_failing_works_share_is_told_while_the_works_before_it_are_still_being_completed() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let completion = Arc::new(Notify::new());
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())))
        .holding_completion(completion.clone());
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(list[1], RunId(list[1].0), to);
    let (mut s1, mut s2) = (Stop::never(), Stop::never().hosting(reply.hosting()));
    let lands = async {
        let one = checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1).await;
        let one = one.expect("the work is checked").expect("nothing stopped it");
        let landed = merged_before_red(
            &host,
            &places[0],
            (&lots, &list, &list[..1], 0),
            &one.commit,
            &repository,
        );
        landed.await.expect("it lands");
    };
    let share = async {
        let told = async {
            loop {
                let message = said.recv().await.expect("the round listens");
                if let service::Message::Happened {
                    event: engine::Event::LotChecked { check },
                    ..
                } = message
                {
                    break check;
                }
            }
        };
        let told = tokio::time::timeout(std::time::Duration::from_secs(10), told).await;
        let told = told.expect("the share is told before the completion ends");
        completion.notify_one();
        told
    };
    let (share, (), red) = tokio::join!(
        share,
        lands,
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
    );
    red.expect("the work is checked").expect("nothing stopped it");
    assert_eq!(share.outcome, work::LotOutcome::Failed { red: list[1].0 });
    assert_eq!(share.works, [1, 2]);
}

// Where the second work's commit is the first that fails, the one before it lands alone, by the merge of a work checked
// by itself. Fails where a lot of one work before the failing one is left to be checked again.
#[tokio::test]
async fn one_work_before_the_first_failing_one_lands_alone() {
    let repo = Repo::new("true");
    let works = [(1, "one.txt", "One.\n"), (2, "two.txt", "Two.\n")];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let lands = async {
        let one = checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1).await;
        let one = one.expect("the work is checked").expect("nothing stopped it");
        let landed = merged_before_red(
            &host,
            &places[0],
            (&lots, &list, &list[..1], 0),
            &one.commit,
            &repository,
        );
        landed.await.expect("it lands");
        one
    };
    let (one, red) = tokio::join!(
        lands,
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
    );
    let red = red.expect("the work is checked").expect("nothing stopped it");
    assert_eq!((&one.failed, &one.held), (&None, &None));
    assert!(red.failed.is_some(), "{red:?}");
    assert!(
        host.asked().contains(&Asked::Merge(Some(one.commit.clone()))),
        "{:?}",
        host.asked()
    );
}

// Where the whole check fails the last commit of the works before the failing one, none of them lands: they wait for
// their new list, and the failing work hands in at once, observing the flaky tests of both runs, each once. Fails where
// a work lands on a failed check, or where the failing work waits for a merge that will not come.
#[tokio::test]
async fn works_before_the_failing_one_whose_last_commit_fails_the_whole_check_do_not_land() {
    not_landed_after(failing("the second fails the whole check")).await;
}

// The whole check of the works before the failing one is held, as what failed it fails on main too: they do not land.
// Fails where a held verdict lands them.
#[tokio::test]
async fn works_before_the_failing_one_whose_whole_check_is_held_do_not_land() {
    let held = Verdict {
        held: Some("it fails on main too".to_string()),
        ..Verdict::default()
    };
    not_landed_after(held).await;
}

async fn not_landed_after(completion: Verdict) {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(observing(failing("the last fails"), "flaky on the last"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))))
        .completes(observing(completion, "flaky on the second"));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (mut s1, mut s2) = (Stop::told_by(told.clone()), Stop::told_by(told));
    let mut third = Stop::never();
    let red = async {
        let red = checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third,
        )
        .await;
        tell.send(true).expect("the others listen");
        red.expect("the work is checked").expect("nothing stopped it")
    };
    let (one, two, red) = tokio::join!(
        checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        red,
    );
    assert!(matches!((&one, &two), (Ok(None), Ok(None))), "{one:?} {two:?}");
    assert_eq!(flaky(&red.observations), ["flaky on the last", "flaky on the second"]);
    // What the failing work hands in of both runs says each run's own commit and works, and what both found once.
    let second = first_parent(&repo, &red.commit);
    let over = the_one(&red.observations, "- a step, flaky on the second");
    assert!(over.contains(&second) && over.contains("W1, W2"), "{over}");
    assert!(!over.contains("W3"), "{over}");
    let over = the_one(&red.observations, "- a step, flaky on the last");
    assert!(over.contains(&red.commit) && over.contains("W1, W2, W3"), "{over}");
    the_one(&red.observations, "- a budget for no step");
}

// Where the push of the works before the failing one is refused, as where main moved, the failing work is not told they
// are on main, so it does not hand in: it waits until the list written anew stops it. Fails where it hands in, which
// would list the lot anew while their merges may still be tried.
#[tokio::test]
async fn a_refused_push_of_the_works_before_the_failing_one_does_not_let_the_failing_one_hand_in() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let refused = Pushed::Refused("main moved".to_string());
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))))
        .pushes(Ok(refused));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let mut third = Stop::told_by(told);
    let lands = async {
        let (one, two) = tokio::join!(
            checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
            checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        );
        let [one, two] = [one, two].map(|c| c.expect("the work is checked").expect("nothing stopped it"));
        let together = &list[..2];
        let (first, second) = tokio::join!(
            merged_before_red(&host, &places[0], (&lots, &list, together, 0), &one.commit, &repository),
            merged_before_red(&host, &places[1], (&lots, &list, together, 1), &two.commit, &repository),
        );
        assert!(first.is_err() && second.is_err(), "{first:?} {second:?}");
        // The failing work has had its chance to hand in before it is stopped.
        tokio::task::yield_now().await;
        tell.send(true).expect("the failing work listens");
    };
    let ((), red) = tokio::join!(
        lands,
        checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third
        ),
    );
    assert!(matches!(red, Ok(None)), "{red:?}");
}

// Main moved before the push of the works before the failing one: neither lands, and the failing work is not let hand
// in by it. Fails where a merge that found main moved counts as landed.
#[tokio::test]
async fn works_before_the_failing_one_that_find_main_moved_do_not_let_the_failing_one_hand_in() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (mut s1, mut s2) = (Stop::never(), Stop::never());
    let mut third = Stop::told_by(told);
    let lands = async {
        let (one, two) = tokio::join!(
            checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
            checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        );
        let [one, two] = [one, two].map(|c| c.expect("the work is checked").expect("nothing stopped it"));
        let (moved, checked_first) = ("moved".to_string(), one.commit.clone());
        let together = &list[..2];
        let second = merged_before_red(&host, &places[1], (&lots, &list, together, 1), &two.commit, &repository);
        // The second work's merge is made ready and waits for the first's, which finds main moved.
        let first = async {
            tokio::task::yield_now().await;
            host.unready(NotMerged::Moved {
                main: moved,
                checked: checked_first,
            });
            merged_before_red(&host, &places[0], (&lots, &list, together, 0), &one.commit, &repository).await
        };
        let (second, first) = tokio::join!(second, first);
        assert!(matches!(first, Err(NotMerged::Moved { .. })), "{first:?}");
        assert!(matches!(second, Err(NotMerged::Moved { .. })), "{second:?}");
        assert_eq!(pushes(&host), Vec::<Vec<String>>::new(), "nothing landed");
        // The failing work has had its chance to hand in before it is stopped.
        tokio::task::yield_now().await;
        tell.send(true).expect("the failing work listens");
    };
    let ((), red) = tokio::join!(
        lands,
        checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third
        ),
    );
    assert!(matches!(red, Ok(None)), "{red:?}");
}

// The request for the whole check of the works before the failing one fails: the round that made it fails with it, the
// other rounds of those works go on as where their commit was not judged, and the failing work hands in its failure.
// Fails where a round waits on for an answer that does not come.
#[tokio::test]
async fn a_failed_request_to_judge_the_works_before_the_failing_one_leaves_no_round_waiting() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let host = Fake::new(&main)
        .judges(Ok(Some(failing("the last fails"))))
        .judges(Ok(Some(Verdict::default())))
        .judges(Ok(Some(failing("the third fails"))))
        .completion_fails(Failed::passing("the host did not answer".to_string()));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let (mut s1, mut s2) = (Stop::told_by(told.clone()), Stop::told_by(told));
    let mut third = Stop::never();
    let red = async {
        let red = checked(
            &repo,
            &host,
            &places[2],
            (&lots, &list, list[2]),
            &repository,
            &mut third,
        )
        .await;
        tell.send(true).expect("the others listen");
        red.expect("the work is checked").expect("nothing stopped it")
    };
    let (one, two, red) = tokio::join!(
        checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1),
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        red,
    );
    assert!(matches!(one, Ok(None)), "{one:?}");
    assert!(two.is_err(), "{two:?}");
    assert!(red.failed.is_some(), "{red:?}");
}

// Where the first work of a lot is the first that fails, nothing lands, and it hands in what the run on the lot's last
// commit found, which the lot's last work, waiting for its new list, does not. Reference: acceptance 9, a flaky test of
// the lot's last commit is handed in once whatever the failing work's place. Fails where it is lost.
#[tokio::test]
async fn a_failing_first_work_of_a_lot_hands_in_the_flaky_test_of_the_lots_last_commit() {
    let repo = Repo::new("true");
    let works = [
        (1, "one.txt", "One.\n"),
        (2, "two.txt", "Two.\n"),
        (3, "three.txt", "Three.\n"),
    ];
    let (list, places, main) = started(&repo, &works).await;
    let mut last = failing("the last fails");
    last.observations = vec!["flaky on the last".to_string()];
    let host = Fake::new(&main)
        .judges(Ok(Some(last)))
        .judges(Ok(Some(failing("an earlier one fails"))))
        .judges(Ok(Some(failing("an earlier one fails"))));
    let (lots, repository) = (lot::Lots::default(), Mutex::new(()));
    let (tell, told) = watch::channel(false);
    let mut s1 = Stop::never();
    let (mut s2, mut s3) = (Stop::told_by(told.clone()), Stop::told_by(told));
    let red = async {
        let red = checked(&repo, &host, &places[0], (&lots, &list, list[0]), &repository, &mut s1).await;
        tell.send(true).expect("the others listen");
        red.expect("the work is checked").expect("nothing stopped it")
    };
    let (red, two, three) = tokio::join!(
        red,
        checked(&repo, &host, &places[1], (&lots, &list, list[1]), &repository, &mut s2),
        checked(&repo, &host, &places[2], (&lots, &list, list[2]), &repository, &mut s3),
    );
    assert!(matches!((&two, &three), (Ok(None), Ok(None))), "{two:?} {three:?}");
    assert!(red.failed.is_some(), "{red:?}");
    assert_eq!(red.observations, ["flaky on the last"]);
}

// What a merge's round holds to say it landed keeps nothing of what the rounds of the lot's check share: a check made
// again on the same list, as after main moved, while that merge's round has not ended, begins with nothing of the check
// before it; and what it says once the merge is on main reaches the check's rounds under way then. Fails where the merge's
// round holds the share of the check all along.
#[test]
fn a_merge_round_holds_nothing_of_what_the_rounds_of_its_lots_check_share() {
    let lots = lot::Lots::default();
    let list = [WorkNumber(1), WorkNumber(2)];
    let landed = lots.landing_of(Some(&list), WorkNumber(1));
    let checking = |work| lots.place(lot::Act::Check, Some(&list), work).expect("in a lot");
    let before = checking(WorkNumber(2));
    before.gather.set(|shared| shared.main = Some("old".to_string()));
    drop(before);
    let again = checking(WorkNumber(2));
    assert_eq!(again.gather.read(|shared| shared.main.clone()), None);
    landed();
    assert!(again.gather.read(|shared| shared.merged.contains(&0)));
}

#[tokio::test]
async fn batch_lands_the_extra_mend_once_and_recognizes_it_on_main() {
    let repo = Repo::new("true");
    let (list, places, base) = started(&repo, &[(1, "one", "one"), (2, "repair", "repair")]).await;
    let host = repo.local();
    let b = branch_of(&places[0], list[0]);
    let work = local_commit_to_land(&repo, &host, &b, &base).await;
    let tip = local_commit_to_land(&repo, &host, &branch_of(&places[1], list[1]), &work).await;
    let Readied::Ready(ready) = host.ready(&b, &work, 0, &mut Stop::never()).await.unwrap() else {
        panic!("not ready")
    };
    assert_eq!(host.land_batch(&[ready], &base, &tip).await.unwrap(), Pushed::Landed);
    let now = run(&repo.project.repo, &["rev-parse", "main"]);
    assert_eq!(now, tip);
    assert_eq!(
        git::standing_on(&repo.project.repo, &now, &tip, 1).await.unwrap(),
        git::Standing::Landed
    );
    assert_eq!(first_parent(&repo, &tip), work);
}
