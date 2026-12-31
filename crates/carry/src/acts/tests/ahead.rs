//! The act that starts the next lot's slowest checks before its turn (decision
//! the-next-lots-slowest-checks-start-early), in a real repository with the fake host: the commits it makes are those
//! the checks of the same works would make; a work that does not merge, a protected file and a host that refuses the
//! start are said and fail nothing; and a check waits only for a run of what it checks.

use std::collections::BTreeMap;
use std::sync::Arc;

use decide::{Outsider, Written};
use store::{First, Item, ItemNumber};

use super::*;
use crate::git::tests::{Repo, TAG, commit, run};
use crate::host::fake::Fake;
use crate::host::{Early, EarlyRun, LotEntry, Verdict};

/// When what asks for the early run was written, which its commits are dated by.
const AT: work::Time = work::Time(1_765_000_000_000);

/// Each work started on main with its file and text committed on its branch: their places, and main.
async fn started(repo: &Repo, works: &[(u64, &str, &str)]) -> (Vec<git::Place>, String) {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let mut places = Vec::new();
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
        places.push(place);
    }
    (places, main)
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

/// The acts on the fake host in the repository, the project protecting `AGENTS.md`.
fn acts(repo: &Repo, host: Fake) -> Acts<Fake> {
    Acts::new(
        Arc::new(host),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
    .declared_by(service::Swap::new(super::Protecting {
        tree: "design/".to_string(),
        paths: vec!["AGENTS.md".to_string()],
        words: Some(crate::acts::asks().protected),
        ..Default::default()
    }))
}

fn write_outside(kept: &mut Work, block: &str, content: &str) {
    let at = kept.tick();
    kept.records.push_written(Written {
        block: block.into(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        said_to: None,
        exchange: None,
        empty: content.is_empty(),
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

/// A round of the engineer flow's cell of the act `ahead` in the second of these works, asked to run `next` beside the
/// lot `turn`, or, given neither, told that nothing is asked any more. `before` is what an earlier round handed in.
fn round(turn: &[u64], next: &[u64], before: Option<&str>) -> Round {
    let flow = super::completion::tests::engineer();
    let cell = (flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("ahead"))
        .expect("the flow has the cell of the act")
        .clone();
    let mut kept = Work::default();
    if let Some(before) = before {
        write_outside(&mut kept, "ahead_run", before);
    }
    let said = |works: &[u64]| {
        let works: Vec<String> = works.iter().map(|n| format!("W{n}")).collect();
        works.join(", ")
    };
    let content = match next.is_empty() {
        true => String::new(),
        false => format!("Checked now: {}. Run ahead: {}.", said(turn), said(next)),
    };
    write_outside(&mut kept, "ahead", &content);
    let records: BTreeMap<_, _> = (turn.iter().chain(next))
        .map(|&n| (WorkNumber(n), (ItemNumber(n + 100), Arc::new(Work::default()))))
        .collect();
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
        work: WorkNumber(next.first().copied().unwrap_or(2)),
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

/// Carries the round of the act out; gives the text it handed in, none where it handed in nothing.
async fn carried(acts: &Acts<Fake>, repo: &Repo, round: &Round) -> Option<String> {
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let outputs = [(BlockId::from("ahead_run"), None)];
    let done = (acts.inner)
        .run_ahead(round, acts.inner.host.as_ref(), &branch, &outputs, &mut Stop::never())
        .await
        .expect("the act does not fail");
    let Done::HandsIn(came) = done else {
        panic!("the act hands in");
    };
    came.writes.first().map(|write| write.content.clone())
}

fn tree(repo: &Repo, commit: &str) -> String {
    run(&repo.project.repo, &["rev-parse", &format!("{commit}^{{tree}}")])
}

const THREE: [(u64, &str, &str); 3] = [(1, "a.txt", "a\n"), (2, "b.txt", "b\n"), (3, "c.txt", "c\n")];

// Each commit of the early run holds the tree the check of the same work would check, the works that have the turn
// first, whether a merge lands a merge commit or a squash. Fails where the run is of another tree, another order or
// other heads, so that a check would wait for a run that builds something else.
#[tokio::test]
async fn the_commits_run_early_hold_the_trees_the_checks_of_the_same_works_would_check() {
    holds_the_trees_of_the_checks(false).await;
}

#[tokio::test]
async fn the_commits_run_early_for_squash_merges_hold_the_trees_the_checks_would_check() {
    holds_the_trees_of_the_checks(true).await;
}

async fn holds_the_trees_of_the_checks(squashes: bool) {
    let repo = Repo::new("true");
    let (places, main) = started(&repo, &THREE).await;
    let host = Fake::new(&main);
    let host = if squashes { host.squashing() } else { host };
    let acts = acts(&repo, host);
    let said = carried(&acts, &repo, &round(&[1], &[2, 3], None)).await.expect("said");
    let [(base, entries)] = &acts.inner.host.aheads()[..] else {
        panic!("one early run: {said}");
    };
    let heads: Vec<String> = (places.iter())
        .map(|place| run(&place.dir, &["rev-parse", "HEAD"]))
        .collect();
    let merged = |onto: &str, head: &str| run(&repo.project.repo, &["merge-tree", "--write-tree", onto, head]);
    assert_eq!(tree(&repo, base), merged(&main, &heads[0]));
    let works: Vec<(u64, &str)> = entries.iter().map(|e| (e.work, e.head.as_str())).collect();
    assert_eq!(works, [(2, heads[1].as_str()), (3, heads[2].as_str())]);
    assert_eq!(tree(&repo, &entries[0].commit), merged(base, &heads[1]));
    assert_eq!(tree(&repo, &entries[1].commit), merged(&entries[0].commit, &heads[2]));
    let parents = run(
        &repo.project.repo,
        &["rev-list", "--parents", "-n1", &entries[0].commit],
    );
    assert_eq!(parents.split(' ').count(), if squashes { 2 } else { 3 }, "{parents}");
    assert!(said.contains(&format!("W2 at {}", heads[1])), "{said}");
    assert!(said.contains(&tree(&repo, base)), "{said}");
}

// A first work of the next lot that does not merge, or changes a protected file the owner has not let merge, and a host
// that refuses the start, are each said in what the act hands in, with no failure that would hold or pause the work.
// Fails where the act fails, says nothing, or starts a run.
#[tokio::test]
async fn an_early_run_that_cannot_be_started_is_said_and_fails_nothing() {
    says_it_could_not_start((2, "b.txt", "b\n"), Some("the dispatch was refused")).await;
}

#[tokio::test]
async fn an_early_run_of_a_work_that_does_not_merge_is_said_and_not_started() {
    says_it_could_not_start((2, "a.txt", "other\n"), None).await;
}

#[tokio::test]
async fn an_early_run_of_a_protected_change_is_said_and_not_started() {
    says_it_could_not_start((2, "AGENTS.md", "changed\n"), None).await;
}

async fn says_it_could_not_start(second: (u64, &str, &str), refusing: Option<&str>) {
    let repo = Repo::new("true");
    let (_, main) = started(&repo, &[(1, "a.txt", "a\n"), second]).await;
    let host = Fake::new(&main);
    let host = match refusing {
        Some(why) => host.refusing_ahead(why),
        None => host,
    };
    let acts = acts(&repo, host);
    let said = carried(&acts, &repo, &round(&[1], &[2], None)).await.expect("said");
    assert!(said.starts_with("No check was run early for W2: "), "{said}");
    if let Some(why) = refusing {
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(acts.inner.host.aheads(), Vec::<(String, Vec<LotEntry>)>::new());
}

// A round told that nothing is asked any more cancels the runs the work started before and hands in nothing, so that no
// check runs again for it. Fails where the runs go on or a new version of the output is written.
#[tokio::test]
async fn a_withdrawn_request_cancels_the_runs_started_and_hands_in_nothing() {
    let repo = Repo::new("true");
    let (_, main) = started(&repo, &THREE[..2]).await;
    let acts = acts(&repo, Fake::new(&main));
    let said = carried(&acts, &repo, &round(&[1], &[2], None)).await.expect("said");
    let again = round(&[], &[], Some(&said));
    assert_eq!(carried(&acts, &repo, &again).await, None);
    let [cancelled] = &acts.inner.host.cancelled_ahead()[..] else {
        panic!("one request to cancel");
    };
    assert_eq!(cancelled.len(), 1);
}

// A check of commits that begin with the works of an early run, each at its head, on the tree of main the run was made
// on, waits for that run; where main's tree, a head, the works or their order differ, it waits for none and the run is
// cancelled. Fails where a check waits for a run of something else, or leaves it going.
#[tokio::test]
async fn a_check_waits_only_for_a_run_of_what_it_checks_and_cancels_the_others() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let entry = |work: u64, head: &str| LotEntry {
        work,
        item: work + 100,
        head: head.to_string(),
        commit: format!("commit-{work}"),
    };
    let commits = [entry(2, "h2"), entry(3, "h3")];
    let early = |base: &str, works: &[(u64, &str)]| Early {
        base: base.to_string(),
        works: (works.iter())
            .map(|&(work, head)| (WorkNumber(work), head.to_string()))
            .collect(),
        runs: vec![EarlyRun {
            workflow: "proof.yml".to_string(),
            call: "call".to_string(),
        }],
    };
    let now = tree(&repo, &main);
    for (of, waits) in [
        (early(&now, &[(2, "h2"), (3, "h3")]), true),
        (early(&now, &[(2, "h2")]), true),
        (early("another", &[(2, "h2")]), false),
        (early(&now, &[(2, "other")]), false),
        (early(&now, &[(3, "h3")]), false),
        (early(&now, &[(2, "h2"), (3, "h3"), (4, "h4")]), false),
    ] {
        let host = Fake::new(&main);
        let mut stop = Stop::never();
        super::ahead::follow(
            &host,
            &repo.project,
            (&Mutex::new(()), &repo.place(WorkNumber(2))),
            (&commits, &main),
            std::slice::from_ref(&of),
            &mut stop,
        )
        .await
        .expect("the runs are judged");
        assert_eq!(stop.follows("proof.yml").is_some(), waits, "{of:?}");
        assert_eq!(host.cancelled_ahead().is_empty(), waits, "{of:?}");
    }
}

// A start that got no answer is named by its call beside the runs started and said with its reason, and a later
// withdrawal cancels it with them. Fails where the run goes unnamed, its reason unsaid, or the text is not read back.
#[tokio::test]
async fn a_start_with_no_answer_stays_named_and_is_cancelled_with_the_others() {
    let repo = Repo::new("true");
    let (_, main) = started(&repo, &THREE[..2]).await;
    let acts = acts(&repo, Fake::new(&main).unanswered_ahead("connection reset by peer"));
    let said = carried(&acts, &repo, &round(&[1], &[2], None)).await.expect("said");
    assert!(said.contains("gate.yml as call-"), "{said}");
    assert!(said.contains("gate.yml: connection reset by peer"), "{said}");
    let again = round(&[], &[], Some(&said));
    assert_eq!(carried(&acts, &repo, &again).await, None);
    let [cancelled] = &acts.inner.host.cancelled_ahead()[..] else {
        panic!("one request to cancel");
    };
    assert_eq!(cancelled.len(), 2, "{said}");
}

// An act told to stop as its runs are started hands in nothing, so it cancels them: no record would name them after.
// Fails where the runs go on.
#[tokio::test]
async fn runs_started_as_the_act_is_told_to_stop_are_cancelled() {
    let repo = Repo::new("true");
    let (_, main) = started(&repo, &THREE).await;
    let (told, stopped) = tokio::sync::watch::channel(false);
    let acts = acts(&repo, Fake::new(&main).stopping_ahead(told));
    let round = round(&[1], &[2], None);
    let place = repo.place(round.work);
    let branch = branch_of(&place, round.work);
    let outputs = [(BlockId::from("ahead_run"), None)];
    let mut stop = Stop::told_by(stopped);
    let done = (acts.inner)
        .run_ahead(&round, acts.inner.host.as_ref(), &branch, &outputs, &mut stop)
        .await
        .expect("the act does not fail");
    assert!(matches!(done, Done::Stopped));
    let [cancelled] = &acts.inner.host.cancelled_ahead()[..] else {
        panic!("one request to cancel");
    };
    assert_eq!(cancelled.len(), 1);
}

// Once the lot's last commit is judged, nothing judged after it, as a step of the search for the work that failed it,
// waits for an early run. Fails where the runs to follow stay.
#[tokio::test]
async fn nothing_judged_after_the_lot_s_last_commit_waits_for_an_early_run() {
    let repo = Repo::new("true");
    let (places, main) = started(&repo, &[(1, "a.txt", "a\n")]).await;
    let host = Fake::new(&main).judges(Ok(Some(Default::default())));
    let branch = branch_of(&places[0], WorkNumber(1));
    let entry = LotEntry::new(&branch, main.clone(), main.clone());
    let mut stop = Stop::never();
    stop.set_follows(vec![EarlyRun {
        workflow: "proof.yml".to_string(),
        call: "call".to_string(),
    }]);
    (crate::host::lot_verdict(
        &host,
        &branch,
        &[entry],
        &main,
        (crate::host::Asking::Round(RunId(1), 1), &Mutex::new(())),
        &mut stop,
    )
    .await)
        .expect("judged");
    assert_eq!(stop.follows("proof.yml"), None);
}

/// The first round of the check of `work`, one of a lot of the works 1 and 2, its head `head`, the early run `ahead`
/// kept with it where it brought one.
fn check_round(work: u64, head: &str, ahead: Option<&str>) -> Round {
    let mut round = round(&[], &[], ahead);
    round.work = WorkNumber(work);
    round.cell = (round.flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("check"))
        .expect("the flow has the check")
        .clone();
    // No judge's reading of the work's head is held against it: the block of the head is none of the outside's.
    for block in Arc::make_mut(&mut round.flow).blocks.values_mut() {
        if block.writers.outside.as_deref() == Some("head") {
            block.writers.outside = None;
        }
    }
    let kept = Arc::make_mut(&mut round.kept);
    write_outside(kept, "lot", "Checked and merged together, in this order: W1, W2.");
    write_outside(kept, "head", head);
    let at = kept.tick();
    kept.records.push_rounds(decide::Round { run: RunId(1), at });
    kept.moments.push(work::Moment {
        from: at,
        at: AT,
        launch: None,
        applied: None,
    });
    round
}

// The check step reads the early run from the records of a work of its lot that is not the last, and has the verdict
// wait for it where it is of the lot's works on main's tree, and cancels it where it is not. Fails where the run is not
// read, is read from the last work alone, or is waited for or left going where it is of something else.
#[tokio::test]
async fn the_check_of_a_lot_takes_the_early_run_a_work_before_the_last_brings() {
    checks_a_lot_with_an_early_run(true).await;
}

#[tokio::test]
async fn the_check_of_a_lot_cancels_an_early_run_of_something_else() {
    checks_a_lot_with_an_early_run(false).await;
}

// A branch that took main in since the early run started holds the work it ran: the check waits for it. One that got a
// commit of the work's own does not. Fails where the run is cancelled for the merge, or waited for despite the commit.
#[tokio::test]
async fn the_check_takes_the_early_run_of_a_branch_that_took_main_in_since() {
    checks_a_branch_that_took_main_in(true).await;
}

#[tokio::test]
async fn the_check_cancels_the_early_run_of_a_branch_with_a_commit_since() {
    checks_a_branch_that_took_main_in(false).await;
}

async fn checks_a_branch_that_took_main_in(applies: bool) {
    let repo = Repo::new("true");
    let (places, _) = started(&repo, &[(1, "a.txt", "a\n")]).await;
    let heads = tips(&places);
    let main = commit(&repo.project.repo, "c.txt", "x\n");
    run(
        &places[0].dir,
        &["merge", "-q", "--no-ff", "-m", "Take main in", "main"],
    );
    if !applies {
        commit(&places[0].dir, "d.txt", "x\n");
    }
    checks_after_an_early_run(&repo, &main, &heads, tree(&repo, &main), applies).await;
}

fn tips(places: &[git::Place]) -> Vec<String> {
    (places.iter())
        .map(|place| run(&place.dir, &["rev-parse", "HEAD"]))
        .collect()
}

async fn checks_a_lot_with_an_early_run(applies: bool) {
    let repo = Repo::new("true");
    let (places, main) = started(&repo, &[(1, "a.txt", "a\n"), (2, "b.txt", "b\n")]).await;
    let base = if applies {
        tree(&repo, &main)
    } else {
        "another".to_string()
    };
    checks_after_an_early_run(&repo, &main, &tips(&places), base, applies).await;
}

/// Checks the works at `heads` on `main`, one alone or the lot of the works 1 and 2, work 1 bringing an early run of them
/// on the tree `base`, and holds that the run is waited for, or cancelled, as `applies` says.
async fn checks_after_an_early_run(repo: &Repo, main: &str, heads: &[String], base: String, applies: bool) {
    let words = super::words().ahead.expect("the words of the act");
    let works: Vec<String> = (heads.iter().enumerate())
        .map(|(n, head)| flow::agents::fill(&words.work, &[("work", &format!("W{}", n + 1)), ("head", head)]))
        .collect();
    let runs = flow::agents::fill(&words.run, &[("workflow", "proof.yml"), ("call", "early-call")]);
    let brought = flow::agents::fill(
        &words.started,
        &[("works", &works.join(&words.between)), ("base", &base), ("runs", &runs)],
    );
    let acts = acts(repo, Fake::new(main).judges(Ok(Some(Verdict::default()))));
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let answering = tokio::spawn(async move {
        while let Some(message) = said.recv().await {
            if let service::Message::HappenedAndKept { kept, .. } = message {
                // default: a stop that no longer waits has nothing to be told.
                let _ = kept.send(true);
            }
        }
    });
    let checked = async |round: Round| {
        let reply = RoundReply::new(round.work, RunId(1), to.clone());
        let mut stop = Stop::never().hosting(reply.hosting());
        acts.inner.act(&round, &reply.teller(), &mut stop).await
    };
    let mut first = check_round(1, &heads[0], Some(&brought));
    match heads.get(1) {
        Some(second) => {
            let (first, last) = tokio::join!(checked(first), checked(check_round(2, second, None)));
            first.expect("the first work is checked");
            last.expect("the last work is checked");
        }
        None => {
            let alone = "Checked and merged together, in this order: W1.";
            write_outside(Arc::make_mut(&mut first.kept), "lot", alone);
            checked(first).await.expect("the work is checked");
        }
    }
    answering.abort();
    let call = applies.then(|| "early-call".to_string());
    assert_eq!(acts.inner.host.followed(), [call], "{applies}");
    assert_eq!(acts.inner.host.cancelled_ahead().is_empty(), applies);
}

// The act carried out again, as a round tried again does, makes the commits it made before, dated by what asked for
// them, so that the host finds the runs started on them. Fails where the commits differ.
#[tokio::test]
async fn the_act_carried_out_again_makes_the_commits_it_made_before() {
    let repo = Repo::new("true");
    let (_, main) = started(&repo, &THREE[..2]).await;
    let acts = acts(&repo, Fake::new(&main));
    let round = round(&[1], &[2], None);
    let first = carried(&acts, &repo, &round).await;
    assert_eq!(carried(&acts, &repo, &round).await, first);
    let [before, again] = &acts.inner.host.aheads()[..] else {
        panic!("carried out twice");
    };
    assert_eq!(before, again);
    let date = run(&repo.project.repo, &["log", "-1", "--format=%ct", &before.1[0].commit]);
    assert_eq!(date, (AT.0 / 1000).to_string());
}

// A work after the first of the next lot that changes a protected file the owner has not let merge is left out with the
// works after it, and the works before it are run. Fails where a commit of such a work is run, or of a work after it.
#[tokio::test]
async fn a_later_work_of_the_next_lot_that_may_not_be_run_is_left_out_with_those_after_it() {
    let repo = Repo::new("true");
    // W4 has no branch: it is after the work left out, so nothing of it is read.
    let works = [(1, "a.txt", "a\n"), (2, "b.txt", "b\n"), (3, "AGENTS.md", "changed\n")];
    let (_, main) = started(&repo, &works).await;
    let acts = acts(&repo, Fake::new(&main));
    let said = carried(&acts, &repo, &round(&[1], &[2, 3, 4], None))
        .await
        .expect("said");
    let [(_, entries)] = &acts.inner.host.aheads()[..] else {
        panic!("one early run: {said}");
    };
    let run_of: Vec<u64> = entries.iter().map(|entry| entry.work).collect();
    assert_eq!(run_of, [2], "{said}");
}

// A work of the lot that has the turn that does not merge leaves nothing to run the next lot on. Fails where a run is
// started without it, on a tree that no check will be of.
#[tokio::test]
async fn a_work_of_the_turn_lot_that_does_not_merge_leaves_nothing_to_run_ahead() {
    let repo = Repo::new("true");
    let works = [(1, "a.txt", "a\n"), (2, "b.txt", "b\n"), (3, "a.txt", "other\n")];
    let (_, main) = started(&repo, &works).await;
    let acts = acts(&repo, Fake::new(&main));
    let said = carried(&acts, &repo, &round(&[1, 3], &[2], None)).await.expect("said");
    assert!(said.starts_with("No check was run early for W2: W3 "), "{said}");
    assert_eq!(acts.inner.host.aheads(), Vec::<(String, Vec<LotEntry>)>::new());
}
