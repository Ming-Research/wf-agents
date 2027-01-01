//! What the acts do around a work's end and its checks: letting go of what they made for a work that ended, what the
//! work's pull request says of it, and writing what the host says beside its verdict.

use std::sync::Arc;

use decide::{Outsider, Written};
use store::{First, Item, ItemNumber};
use work::Time;

use super::*;
use crate::git::tests::{Repo, TAG, commit, run, started_and_listed, write_ignored};
use crate::host::fake::{Asked, Fake, Told};
use crate::host::{Ended, Verdict};

const WORK: WorkNumber = WorkNumber(1);

/// The acts on the fake host in the repository.
fn acts(repo: &Repo, host: Fake) -> Acts<Fake> {
    Acts::new(
        Arc::new(host),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
    .declared_by(designed())
}

/// What the declaration gives the acts of the tests' project: its design tree is `design/`.
fn designed() -> Arc<service::Swap<super::Protecting>> {
    service::Swap::new(super::Protecting {
        tree: "design/".to_string(),
        ..Default::default()
    })
}

/// The work's item, of this title.
fn item(title: &str) -> Item {
    let first = First {
        title: title.to_string(),
        level: None,
        project: None,
        depends_on: Vec::new(),
        tags: Vec::new(),
        continues: None,
    };
    Item::new(ItemNumber(1), Time(0), first, Vec::new())
}

/// The work, which ended so, as its release is given.
fn release(end: End) -> Release {
    let flow = Arc::new(acts_flow());
    Release {
        completion_proof: None,
        work: WORK,
        end,
        flow,
        item: item("Greet the user"),
        kept: Arc::new(Work::default()),
    }
}

/// The flow of the end-to-end tests, which has every act.
fn acts_flow() -> Compiled {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
    let source = flow::read(&dir).unwrap();
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = flow::Has {
        sources: names(&["tree", "main", "running"]),
        acts: names(&["start", "check", "merge"]),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

/// What a work that merged through its pull request releases: its records keep the pull request it was checked through.
fn release_checked() -> Release {
    let mut release = release(End::Merged);
    let mut kept = Work::default();
    kept.pulls.push(work::Pulled {
        at: decide::Seq(1),
        number: 7,
        url: "https://github.example/pull/7".to_string(),
    });
    release.kept = Arc::new(kept);
    release
}

/// Starts the work in the repository and commits on its branch.
async fn started(repo: &Repo) {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    let branch = Branch {
        work: WORK,
        item: store::ItemNumber(36),
        title: "Greet the user",
        about: "",
        place: &place,
        continues: None,
        batch: false,
    };
    let started = start(
        &repo.project,
        &Fake::new(&main),
        &branch,
        &Mutex::new(()),
        &Stop::never(),
    )
    .await
    .expect("the work starts");
    commit(&started.place.dir, "farewell.txt", "Bye.\n");
}

#[tokio::test]
async fn a_merged_work_has_its_worktrees_taken_away_its_branch_kept_and_the_host_told_it_merged() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let acts = acts(&repo, Fake::new(&main));
    acts.inner.release(&release_checked()).await.expect("it lets go");
    assert!(!place.dir.exists(), "the worktree is taken away");
    let listed = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
    assert!(!listed.contains(&place.dir.display().to_string()), "{listed}");
    assert_eq!(
        run(&repo.project.repo, &["rev-parse", &place.reference()]),
        head,
        "the branch stays"
    );
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::End(place.branch.clone(), Ended::Merged(None))],
        "the host lets go knowing the work merged"
    );
    // Given again, as after the engine started again, it finds it done.
    acts.inner.release(&release_checked()).await.expect("it lets go");
}

// The host is told the commit the work's merge landed on main, which a pull request still open is closed saying. Fails
// where the commit of the work's merge row is not passed on.
#[tokio::test]
async fn the_host_is_told_the_commit_a_merged_works_merge_landed() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    let mut merged = release_checked();
    let mut kept = (*merged.kept).clone();
    kept.merges.push(work::Merged {
        at: decide::Seq(1),
        checked: "c0ffee".to_string(),
        commit: "beef".to_string(),
    });
    merged.kept = Arc::new(kept);
    acts.inner.release(&merged).await.expect("it lets go");
    let ended = Ended::Merged(Some("beef".to_string()));
    assert_eq!(acts.inner.host.asked(), [Asked::End(repo.place(WORK).branch, ended)]);
}

// A work that ends as merged with no pull request, as one that delivers or concludes, has none to close and no branch
// on the host to delete: the host is not told it merged one. Fails where such a work is let go as one that merged its
// pull request.
#[tokio::test]
async fn a_work_that_ended_as_merged_with_no_pull_request_is_not_let_go_as_one_whose_pull_request_merged() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    acts.inner.release(&release(End::Merged)).await.expect("it lets go");
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::End(repo.place(WORK).branch, Ended::NoPull)]
    );
}

#[tokio::test]
async fn a_cancelled_work_has_what_the_host_holds_closed_and_its_worktree_taken_away_uncommitted_and_all() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    std::fs::write(place.dir.join("draft.txt"), "Not yet.\n").unwrap();
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    acts.inner.release(&release(End::Cancelled)).await.expect("it lets go");
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::End(place.branch.clone(), Ended::Unmerged)]
    );
    assert!(!place.dir.exists());
    run(&repo.project.repo, &["rev-parse", "--verify", &place.reference()]);
}

// A work that ends is left no temporary directory, and another work's stays. Fails where the release leaves what the
// work's agents wrote, or takes away more than the work's own directory.
#[tokio::test]
async fn a_works_release_removes_its_temporary_directory_and_no_other_works() {
    let repo = Repo::new("true");
    started(&repo).await;
    let temp = tempfile::tempdir().unwrap();
    let [ended, other] = [WORK, WorkNumber(2)].map(|work| crate::tools::work_dir(temp.path(), TAG, work));
    for dir in [&ended, &other] {
        std::fs::create_dir_all(dir.join("results")).unwrap();
        std::fs::write(dir.join("fix.py"), "x").unwrap();
    }
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let mut acts = acts(&repo, Fake::new(&main));
    Arc::get_mut(&mut acts.inner).expect("not shared yet").temp = temp.path().to_path_buf();
    acts.inner.release(&release(End::Cancelled)).await.expect("it lets go");
    assert!(!ended.exists());
    assert!(other.join("fix.py").is_file());
}

#[tokio::test]
async fn completion_release_preserves_an_ignored_draft() {
    let repo = Repo::new("true");
    let main = commit(&repo.project.repo, ".gitignore", "notes.local\n");
    let place = repo.place(WORK);
    git::start(&repo.project, &place, &main, &main, ()).await.unwrap();

    let draft = place.dir.join("notes.local");
    std::fs::write(&draft, "Notes that have not been handed in.\n").unwrap();
    assert_eq!(run(&place.dir, &["check-ignore", "notes.local"]), "notes.local");
    let result = acts(&repo, Fake::new(&main))
        .inner
        .release(&completed_release(&main))
        .await;
    assert!(
        draft.is_file(),
        "completion release discarded the ignored draft and returned {result:?}"
    );
    let why = result.expect_err("pending work must prevent release");
    assert!(why.contains("notes.local"), "{why}");
    assert_eq!(
        std::fs::read_to_string(&draft).unwrap(),
        "Notes that have not been handed in.\n"
    );
}

#[tokio::test]
async fn completion_release_preserves_an_ignored_draft_in_an_initialized_submodule() {
    let (repo, place, main) = completion_submodule().await;
    let lib = place.dir.join("lib");
    let draft = lib.join("notes.local");
    let status = [
        "status",
        "--porcelain=v1",
        "--untracked-files=normal",
        "--ignored",
        "--ignore-submodules=none",
    ];
    assert_eq!(run(&place.dir, &status), "");
    assert_eq!(run(&lib, &status), "!! notes.local");

    let acts = acts(&repo, Fake::new(&main));
    let result = acts.inner.release(&completed_release(&main)).await;
    assert!(
        draft.is_file(),
        "completion release discarded the submodule's ignored draft and returned {result:?}"
    );
    let why = result.expect_err("pending submodule work must prevent release");
    assert!(why.contains("lib/notes.local"), "{why}");
    assert_eq!(std::fs::read_to_string(&draft).unwrap(), SUBMODULE_NOTES);
    assert!(acts.inner.host.asked().is_empty());
}

#[tokio::test]
async fn completion_release_refuses_a_submodule_with_a_different_git_worktree_root() {
    let (repo, place, main) = completion_submodule().await;
    let lib = place.dir.join("lib");
    let clean = repo.data.join("clean-checkout");
    std::fs::create_dir(&clean).unwrap();
    std::fs::copy(lib.join("x.txt"), clean.join("x.txt")).unwrap();
    run(&lib, &["config", "core.worktree", clean.to_str().unwrap()]);
    assert_eq!(
        run(&lib, &["rev-parse", "--show-toplevel"]),
        clean.canonicalize().unwrap().to_str().unwrap()
    );
    let status = ["status", "--porcelain=v1", "--ignored", "--ignore-submodules=none"];
    assert_eq!(run(&place.dir, &status), "");
    assert_eq!(run(&lib, &status), "");

    let acts = acts(&repo, Fake::new(&main));
    let result = acts.inner.release(&completed_release(&main)).await;
    let draft = lib.join("notes.local");
    assert!(draft.is_file(), "release discarded the draft and returned {result:?}");
    let why = result.expect_err("a different Git worktree root must prevent release");
    assert!(
        why.contains(&lib.canonicalize().unwrap().display().to_string()),
        "{why}"
    );
    assert!(why.contains("worktree root"), "{why}");
    assert_eq!(std::fs::read_to_string(&draft).unwrap(), SUBMODULE_NOTES);
    assert!(acts.inner.host.asked().is_empty());
}

const SUBMODULE_NOTES: &str = "Notes in the submodule.\n";

async fn completion_submodule() -> (Repo, git::Place, String) {
    let (repo, _, _) = Repo::with_a_submodule("true");
    let main = run(&repo.project.repo, &["rev-parse", "HEAD"]);
    let place = repo.place(WORK);
    git::start(&repo.project, &place, &main, &main, ()).await.unwrap();

    // Install the fixture's checkout at the gitlink and give it a gitfile, as an initialized submodule has.
    let lib = place.dir.join("lib");
    std::fs::rename(repo.project.repo.join("lib"), &lib).unwrap();
    write_ignored(&lib, "notes.local", SUBMODULE_NOTES);
    let git_dir = repo.data.join("lib.git");
    std::fs::rename(lib.join(".git"), &git_dir).unwrap();
    std::fs::write(lib.join(".git"), format!("gitdir: {}\n", git_dir.display())).unwrap();
    (repo, place, main)
}

fn completed_release(main: &str) -> Release {
    let reference = ("checked_checkout".into(), decide::Seq(1));
    let mut release = release(End::Completed);
    Arc::make_mut(&mut release.kept).contents.insert(
        reference.clone(),
        serde_json::json!({ "head": main, "main": main, "version_numbers": {} })
            .to_string()
            .into(),
    );
    release.completion_proof = Some(reference);
    release
}

#[tokio::test]
async fn a_work_whose_item_was_merged_outside_the_engine_has_what_the_host_holds_closed_as_one_that_did_not_merge() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    acts.inner
        .release(&release(End::MergedOutside))
        .await
        .expect("it lets go");
    // Its own pull request, if it opened one, was not what merged: the host closes it, as for a cancel.
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::End(place.branch.clone(), Ended::Unmerged)]
    );
    assert!(!place.dir.exists(), "the worktree is taken away");
}

#[tokio::test]
async fn a_work_that_never_started_has_nothing_to_take_away() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    acts.inner.release(&release(End::Cancelled)).await.expect("it lets go");
    assert_eq!(
        acts.inner.host.asked(),
        [Asked::End(repo.place(WORK).branch, Ended::Unmerged)]
    );
}

#[tokio::test]
async fn letting_go_that_fails_is_said_once_for_the_owner_and_not_tried_again() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let host = Fake::new(&main);
    host.ending(Some("GitHub cannot be reached"));
    let acts = acts(&repo, host);
    let tried = acts.inner.release(&release(End::Cancelled)).await;
    assert_eq!(
        tried,
        Err("GitHub cannot be reached".to_string()),
        "what failed is said"
    );
    let tries = (acts.inner.host.asked().iter())
        .filter(|a| matches!(a, Asked::End(..)))
        .count();
    assert_eq!(tries, 1);
    assert!(
        repo.place(WORK).dir.exists(),
        "nothing is taken away before the host let go"
    );
}

/// Starts another work in the repository, with a change not committed in its worktree.
async fn another(repo: &Repo) -> git::Place {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let other = repo.place(WorkNumber(2));
    let branch = Branch {
        work: WorkNumber(2),
        item: store::ItemNumber(36),
        title: "Say goodbye",
        about: "",
        place: &other,
        continues: None,
        batch: false,
    };
    start(
        &repo.project,
        &Fake::new(&main),
        &branch,
        &Mutex::new(()),
        &Stop::never(),
    )
    .await
    .expect("it starts");
    std::fs::write(other.dir.join("draft.txt"), "Not yet.\n").unwrap();
    other
}

/// Whether the other work's worktree is there as it was, its change not committed included.
fn intact(repo: &Repo, other: &git::Place) -> bool {
    let listed = run(&repo.project.repo, &["worktree", "list", "--porcelain"]);
    other.dir.join("draft.txt").is_file() && listed.contains(&other.dir.display().to_string())
}

#[tokio::test]
async fn a_works_place_that_is_a_symbolic_link_is_left_and_the_end_goes_on() {
    let repo = Repo::new("true");
    let other = another(&repo).await;
    let place = repo.place(WORK);
    std::os::unix::fs::symlink(&other.dir, &place.dir).unwrap();
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    let done = tokio::time::timeout(Duration::from_secs(10), acts.inner.release(&release(End::Cancelled))).await;
    assert!(done.is_ok(), "the end is not held for ever by the link");
    assert!(intact(&repo, &other), "another work's worktree was taken away");
}

/// A work whose people wrote these blocks, in order.
fn written(blocks: &[(&str, &str)]) -> Work {
    let mut work = Work::default();
    for (block, content) in blocks {
        let at = work.tick();
        work.records.push_written(Written {
            block: (*block).into(),
            by: Outsider::Person,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
        work.contents.insert(((*block).into(), at), (*content).into());
    }
    work
}

#[test]
fn the_work_says_of_itself_the_latest_of_each_block_the_cell_names_in_its_order() {
    let work = written(&[
        ("code", "Greets the user."),
        ("tests", "One test."),
        ("code", "Greets the user by name."),
        ("other", "Not named."),
    ]);
    let named: Vec<BlockId> = vec!["code".into(), "tests".into(), "missing".into()];
    assert_eq!(
        described(&named, &work).expect("held texts"),
        "Greets the user by name.\n\nOne test."
    );
    assert_eq!(described(&[], &work).expect("held texts"), "");
}

#[test]
fn the_work_says_of_itself_what_the_flows_check_names_for_the_acts_and_the_tools_alike() {
    let work = written(&[("code", "Greets the user by name."), ("request", "Greet them.")]);
    assert_eq!(
        about(&acts_flow(), &work).expect("held texts"),
        "Greets the user by name."
    );
}

#[test]
fn the_merge_is_named_by_the_first_line_of_the_latest_name_the_work_wrote_and_else_by_its_number() {
    let commits = super::writes().commits;
    let flow = acts_flow();
    let named = |flow: &Compiled, work: &Work| name(flow, work, WORK, &commits).expect("held texts");
    assert_eq!(named(&flow, &Work::default()), "Work W1");
    assert_eq!(named(&flow, &written(&[("code", "Greets the user.")])), "Work W1");
    let work = written(&[
        ("title", "Greet the user"),
        ("title", "\n  Greet the user by name  \nIt greets them."),
    ]);
    assert_eq!(named(&flow, &work), "Greet the user by name");
    // A flow whose merge is named by no block names it by the work's number, whatever the work wrote.
    let mut unnamed = flow.clone();
    for cell in &mut unnamed.cells {
        cell.named_by = None;
    }
    assert_eq!(named(&unnamed, &work), "Work W1");
}

// The host is given the name of the work's merge, the line the work wrote for it or, where it wrote none, the work's
// number, and never the title of its item, which is in the owner's language: as it says what the commit the merge lands
// is made with, as it judges that commit, and as the work ends. Its verdict is asked for by the round of the check, which
// it finds what it ran for again by after the engine started again.
#[tokio::test]
async fn the_host_is_asked_by_the_checks_round_and_given_the_name_of_the_works_merge_never_its_items_title() {
    let owners = "向用户问好";
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let passes = Verdict {
        failed: None,
        held: None,
        names: Vec::new(),
        by: None,
        notes: Vec::new(),
        observations: Vec::new(),
        budgets: Default::default(),
        part: None,
        took: Default::default(),
        ran_at_least: Default::default(),
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(passes))));
    let code = format!("Greets the user, in commit {head}.");
    let kept = written(&[("code", code.as_str()), ("title", "Greet the user by name")]);
    let round = checking(item(owners), kept);
    let (to, _told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(4), to).teller();
    let checked = acts.inner.act(&round, &teller, &mut Stop::never()).await;
    assert!(
        matches!(checked, Ok(Done::HandsIn(..))),
        "the check hands in what it found"
    );
    let ended = Release {
        item: item(owners),
        ..release(End::Cancelled)
    };
    acts.inner.release(&ended).await.expect("it lets go");
    let named = "Greet the user by name";
    assert_eq!(acts.inner.host.titles(), [named, named, "Work W1"]);
    assert_eq!(acts.inner.host.askings(), [Asking::Round(RunId(4), 2)]);
}

/// The first round of the start's run 1 of the work, whose item is this.
fn starting(item: Item) -> Round {
    let flow = Arc::new(acts_flow());
    let start = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some("start"));
    Round {
        ahead: Default::default(),
        work: WORK,
        flow: flow.clone(),
        cell: start.expect("the flow has a start").clone(),
        run: RunId(1),
        number: 1,
        given: work::Given::Task,
        item,
        kept: Arc::new(Work::default()),
        lines: Default::default(),
        known_tests: Default::default(),
        account: None,
        named_items: Default::default(),
        project_notice: None,
    }
}

/// What the start act writes for the item, on the host given.
async fn start_wrote(repo: &Repo, host: Fake, item: Item) -> String {
    let acts = acts(repo, host);
    let (to, _told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(1), to).teller();
    let done = acts.inner.act(&starting(item), &teller, &mut Stop::never()).await;
    let Ok(Done::HandsIn(came)) = done else {
        panic!("the start hands in what it wrote");
    };
    came.writes[0].content.clone()
}

#[tokio::test]
async fn the_start_says_what_the_item_continues_and_the_start_of_one_that_continues_nothing_says_what_it_did() {
    let repo = Repo::new("true");
    let dir = &repo.project.repo;
    let main = run(dir, &["rev-parse", "main"]);
    run(dir, &["switch", "-q", "-c", "old"]);
    let old = commit(dir, "old.txt", "Old.\n");
    run(dir, &["switch", "-q", "main"]);
    let mut continuing = item("Greet the user");
    continuing.continues = Some(store::Continues::Branch("old".to_string()));
    let said = start_wrote(&repo, Fake::new(&main).continued_at(Ok(old.clone())), continuing).await;
    assert!(said.contains("It continues the branch old: "), "{said}");
    assert!(said.contains(&format!("the commit {main} of main")), "{said}");
    assert!(said.contains(&repo.place(WORK).reference()), "{said}");
    assert_eq!(run(dir, &["rev-parse", &repo.place(WORK).reference()]), old);

    // The same repository, the work of an item that continues nothing: from main, in the words it always had.
    let other = Repo::new("true");
    let main = run(&other.project.repo, &["rev-parse", "main"]);
    let said = start_wrote(&other, Fake::new(&main), item("Greet the user")).await;
    assert!(
        said.contains(&format!("which started from the commit {main} of main.")),
        "{said}"
    );
    assert!(!said.contains("continues"), "{said}");
}

/// The second round of the check's run 4 of the work as it is kept. Where the records hold no first round of the run,
/// one is put in them, with its time: the check dates the commit it makes to be landed by when its run began.
fn checking(item: Item, mut kept: Work) -> Round {
    if work::sessions::began_at(&kept, RunId(4), 1).is_none() {
        let at = kept.tick();
        kept.records.push_rounds(decide::Round { run: RunId(4), at });
        let moment = work::Moment {
            from: at,
            at: Time(1_765_000_000_000),
            launch: None,
            applied: None,
        };
        kept.moments.push(moment);
    }
    let flow = Arc::new(acts_flow());
    let check = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some("check"));
    Round {
        ahead: Default::default(),
        work: WORK,
        flow: flow.clone(),
        cell: check.expect("the flow has a check").clone(),
        run: RunId(4),
        number: 2,
        given: work::Given::Task,
        item,
        kept: Arc::new(kept),
        lines: Default::default(),
        known_tests: Default::default(),
        account: None,
        named_items: Default::default(),
        project_notice: None,
    }
}

// The check's round is told of the head of main the check is made against, in the words the watch of main writes it,
// as the check reads it: main's block at that head is then what the round read, and runs the check no more. A check
// that waited for its turn while main moved, and took that main in, was run again for it (work 5).
#[tokio::test]
async fn the_checks_round_is_told_of_the_head_of_main_it_is_made_against() {
    let repo = Repo::new("true");
    started(&repo).await;
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let passes = Verdict {
        failed: None,
        held: None,
        names: Vec::new(),
        by: None,
        notes: Vec::new(),
        observations: Vec::new(),
        budgets: Default::default(),
        part: None,
        took: Default::default(),
        ran_at_least: Default::default(),
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(passes))));
    let code = format!("Greets the user, in commit {head}.");
    let round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(4), to).teller();
    let checked = acts.inner.act(&round, &teller, &mut Stop::never()).await;
    assert!(
        matches!(checked, Ok(Done::HandsIn(..))),
        "the check hands in what it found"
    );
    let mut said = Vec::new();
    while let Ok(message) = told.try_recv() {
        if let service::Message::Happened {
            event: engine::Event::AdoptedMain {
                run, block, content, ..
            },
            ..
        } = message
        {
            said.push((run, block.to_string(), content));
        }
    }
    assert_eq!(said, [(RunId(4), "main".to_string(), format!("Main is at {main}."))]);
}

// The look at whether the work merges, and the one at whether its commit lands, tell their round of the head of main they
// judged against, as the check does: a round that says nothing of it may name an older main than the one it used.
#[tokio::test]
async fn the_rounds_of_the_looks_are_told_of_the_head_of_main_they_judge_against() {
    // Both looks read one repository, which neither changes: making it is most of the time.
    let repo = Repo::new("true");
    started(&repo).await;
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let acts = acts(&repo, Fake::new(&main));
    for act in ["mergeable", "landable"] {
        let mut kept = Work::default();
        passed_check(&mut kept, &head, &main);
        let mut round = checking(item("Greet the user"), kept);
        round.cell.act = Some(act.to_string());
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        let teller = RoundReply::new(WORK, RunId(4), to).teller();
        let looked = acts.inner.act(&round, &teller, &mut Stop::never()).await;
        assert!(matches!(looked, Ok(Done::HandsIn(..))), "{act}: {:?}", looked.err());
        let mut said = Vec::new();
        while let Ok(message) = told.try_recv() {
            if let service::Message::Happened {
                event: engine::Event::WroteForRound { block, content, .. },
                ..
            } = message
            {
                said.push((block.to_string(), content));
            }
        }
        assert_eq!(said, [("main".to_string(), format!("Main is at {main}."))], "{act}");
    }
}

// The check dates the commit it makes to be landed by when its run began, which the work's records say: where they hold
// no time for the run's first round, the round fails saying so, and the host is asked nothing. Fails where the check
// dates the commit by another time, which a round tried again would not make again.
#[tokio::test]
async fn a_check_whose_run_has_no_time_in_the_records_fails_saying_so() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let mut round = checking(item("Greet the user"), Work::default());
    round.kept = Arc::new(Work::default());
    let (to, _told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(4), to).teller();
    let Err(failed) = acts.inner.act(&round, &teller, &mut Stop::never()).await else {
        panic!("the check went on");
    };
    assert!(
        failed.why.contains("no time for the first round of the check's run 4"),
        "{failed:?}"
    );
    assert_eq!(acts.inner.host.asked(), []);
}

/// Checks the work, whose merge request for `requested` has no answer, and gives what the check said: whether it told
/// the request landed, the value and words of its choice, and what it asked of the host.
async fn checked_with_a_request(repo: &Repo, requested: &str) -> (Vec<bool>, Option<(String, String)>, Vec<Asked>) {
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let code = format!("Greets the user, in commit {head}.");
    let mut kept = written(&[("code", code.as_str())]);
    let at = kept.tick();
    kept.records.push_merge_sent(decide::MergeSent {
        at,
        pull: 7,
        checked: requested.to_string(),
    });
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let round = checking(item("Greet the user"), kept);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    let (mut settled, mut choice) = (Vec::new(), None);
    loop {
        let message = told.recv().await.expect("the round ends");
        let service::Message::Happened { event, .. } = message else {
            continue;
        };
        match event {
            engine::Event::MergeSettled { landed, .. } => settled.push(landed),
            engine::Event::Returned { came, .. } => {
                choice = (came.writes.iter())
                    .find(|h| h.block.to_string() == "passed")
                    .and_then(|h| Some((h.value.clone()?, h.content.to_string())));
                break;
            }
            engine::Event::Failed { .. } => break,
            _ => {}
        }
    }
    (settled, choice, acts.inner.host.asked())
}

/// A started work whose branch has a commit of its own, and that commit.
async fn built(repo: &Repo) -> String {
    started(repo).await;
    commit(&repo.place(WORK).dir, "weather.txt", "Bye.\n")
}

/// A commit holding the tree of `of`, made on `parent` and on no branch, as the check makes the commit a merge lands.
fn made_on(repo: &Repo, of: &str, parent: &str) -> String {
    let tree = format!("{of}^{{tree}}");
    run(
        &repo.project.repo,
        &["commit-tree", &tree, "-p", parent, "-m", "Made to be landed"],
    )
}

/// The check run again over a request whose commit main holds, main having moved on in the same file where `moved_on`.
async fn passes_the_work_main_holds(moved_on: bool) {
    let repo = Repo::new("true");
    let head = built(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let requested = made_on(&repo, &head, &main);
    run(&repo.project.repo, &["merge", "-q", "--ff-only", &requested]);
    if moved_on {
        commit(&repo.project.repo, "weather.txt", "Bye now.\n");
    }
    let (settled, choice, asked) = checked_with_a_request(&repo, &requested).await;
    let (value, words) = choice.expect("the check says");
    assert_eq!(value, "yes", "{words}");
    assert!(
        words.contains(&format!("already holds the commit {requested}")),
        "{words}"
    );
    assert_eq!(settled, Vec::<bool>::new(), "the merge settles it");
    assert_eq!(asked, [Asked::Main]);
}

// A merge request the engine sent and has no answer to, whose commit main holds (git's own merge in the project's
// repository is the oracle: the push landed and its answer was lost): the check run again passes the work, naming the
// commit, and asks the host nothing but main's head. Fails where the check judges by the empty difference from main, or
// judges the work again.
#[tokio::test]
async fn a_check_does_not_fail_a_work_whose_unanswered_merge_request_main_holds() {
    passes_the_work_main_holds(false).await;
}

// The same where main has moved on in the same file since.
#[tokio::test]
async fn a_check_does_not_fail_a_work_main_holds_and_has_moved_on_from() {
    passes_the_work_main_holds(true).await;
}

/// The check over a request main has moved past, the work then conflicting with main where `conflicting`, else
/// changing nothing against it: it is answered as not landed, before the check's own verdict.
async fn answers_a_request_main_moved_past(conflicting: bool) {
    let repo = Repo::new("true");
    let head = built(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let requested = made_on(&repo, &head, &main);
    match conflicting {
        true => commit(&repo.project.repo, "weather.txt", "Ta-ta.\n"),
        // Both files the branch adds, so that its merge changes nothing against main.
        false => {
            commit(&repo.project.repo, "farewell.txt", "Bye.\n");
            commit(&repo.project.repo, "weather.txt", "Bye.\n")
        }
    };
    let (settled, choice, _) = checked_with_a_request(&repo, &requested).await;
    assert_eq!(settled, [false]);
    // A conflict with a main the round's records do not say is no verdict: the round fails in passing.
    let verdict = if conflicting { None } else { Some("no") };
    assert_eq!(choice.map(|(value, _)| value).as_deref(), verdict);
}

// A request whose commit main has moved past can no longer land (git refuses the push that is not forced), so the check
// answers it as not landed where the work then turns out to conflict, before the round ends. Fails where only a merge round answers a request,
// or the answer is told after the verdict.
#[tokio::test]
async fn a_check_answers_a_request_main_moved_past_as_not_landed_before_its_verdict() {
    answers_a_request_main_moved_past(true).await;
}

// The same where the change is empty.
#[tokio::test]
async fn a_check_answers_a_request_main_moved_past_of_a_change_now_empty() {
    answers_a_request_main_moved_past(false).await;
}

/// Checks a work whose merge request has no answer and may still have landed or may still land, as `case` says, and
/// gives what the check told of it.
async fn told_of_a_request_that_may_still_land(case: &str) -> Vec<bool> {
    let repo = Repo::new("true");
    let head = built(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let below = match case {
        "made on others" => made_on(&repo, &head, &main),
        _ => main.clone(),
    };
    let requested = made_on(&repo, &head, &below);
    if case == "a later parent" {
        commit(&repo.project.repo, "other.txt", "Other.\n");
        run(
            &repo.project.repo,
            &["merge", "-q", "--no-ff", "-m", "Merged by hand", &requested],
        );
    }
    checked_with_a_request(&repo, &requested).await.0
}

// While main's head is an ancestor of the requested commit the push may still land: nothing is told. Fails where the
// request is told as not landed.
#[tokio::test]
async fn a_check_leaves_a_request_unanswered_while_main_is_below_its_commit() {
    assert_eq!(told_of_a_request_that_may_still_land("next").await, Vec::<bool>::new());
}

// The same of a commit made on others in a lot, whose push puts them on main together.
#[tokio::test]
async fn a_check_leaves_a_request_unanswered_whose_commit_stands_on_others_of_its_lot() {
    let told = told_of_a_request_that_may_still_land("made on others").await;
    assert_eq!(told, Vec::<bool>::new());
}

// A commit main holds only as a later parent did not land by the request: nothing is told. Fails where it is told as
// not landed, or landed.
#[tokio::test]
async fn a_check_leaves_a_request_unanswered_whose_commit_main_holds_only_as_a_later_parent() {
    let told = told_of_a_request_that_may_still_land("a later parent").await;
    assert_eq!(told, Vec::<bool>::new());
}

// A verdict that holds the work, what failed failing on main as well, writes the check's choice alone, saying so, and
// none of the blocks a failure is written into, so that no cell is told of a failure that is not the work's; and what
// the host found beyond the work is handed in as the check's observations. Well under a second alone: a repository on
// disk and the fake host; no other test holds what a held check hands in.
#[tokio::test]
async fn a_held_check_writes_its_choice_alone_and_hands_in_what_the_host_observed() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let held = Verdict {
        held: Some("Failed on main as well: `b`.".to_string()),
        observations: vec!["The test `a` may be flaky.".to_string()],
        ..Verdict::default()
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(held))));
    let code = format!("Greets the user, in commit {head}.");
    let round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    let came = loop {
        if let service::Message::Happened {
            event: engine::Event::Returned { came, .. },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break came;
        }
    };
    let written: Vec<(String, Option<String>)> = (came.writes.iter())
        .map(|h| (h.block.to_string(), h.value.clone()))
        .collect();
    assert_eq!(written, [("passed".to_string(), Some("no".to_string()))]);
    let content = &came.writes[0].content;
    // What failed, then the commit the check made to be landed and judged.
    let landing =
        format!("would land: main at {main} with the work's branch merged into it. It is not on the work's branch.");
    assert!(
        content.contains("and what fails here also fails on main. The work waits for main to pass, and is checked")
            && content.contains("Failed on main as well: `b`.\n\nThe commit ")
            && content.ends_with(&landing),
        "{content}"
    );
    assert_eq!(came.said.observations, [Arc::<str>::from("The test `a` may be flaky.")]);
    // What it wrote waits for main to move, so that the work waits for main and not for the owner.
    assert_eq!(came.waits_for, Some(BlockId::from("main")));
}

// What the host found of the budgets of the steps (`Verdict::budgets`) is handed in as the check's observations, in the
// words of the check: the steps over their budget, then the budgets that match no step; a work checked alone says nothing
// of a lot. Fails where either is left out, said in other words, or where a lot is named for a work alone. Well under a
// second alone: a repository on disk and the fake host; no other test holds what the check hands in of the budgets.
#[tokio::test]
async fn a_check_hands_in_what_the_host_found_of_the_budgets_as_its_observations() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let found = Verdict {
        budgets: crate::host::Budgets {
            over: vec!["- the step `cargo` is over".to_string()],
            unmatched: vec!["- the step `gone` matches none".to_string()],
        },
        ..Verdict::default()
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(found))));
    let code = format!("Greets the user, in commit {head}.");
    let round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    let came = loop {
        if let service::Message::Happened {
            event: engine::Event::Returned { came, .. },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break came;
        }
    };
    let said = &came.said.observations;
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(
        said[0].starts_with(
            "These steps took longer than the budget the project gives them, in the full workflows of the check on the commit "
        ) && said[0].ends_with(":\n- the step `cargo` is over")
            && !said[0].contains("lot of the works"),
        "{said:?}"
    );
    assert_eq!(
        said[1].as_ref(),
        "Every job of the full workflows passed, yet these budgets match no step they ran, so no step was judged by them. A name or a unit in the file may be wrong:\n- the step `gone` matches none"
    );
}

// How long each workflow usually takes (`Round.lines.workflow_times`) and what the records knew of the heads of main
// when the check's round began (`Round.lines.on_main`) reach the host's
// verdict, in what the host is told of the head of main the check judges on and of no other head: the route from the
// round to the host's stop, which the host reads to find a test or a check that main's head has run before. Fails where
// the stop is built without it, or keeps it for another head. Well under a second alone: a repository on disk and the
// fake host; no other test holds the round to the stop.
#[tokio::test]
async fn the_checks_host_is_told_what_the_records_know_of_the_head_of_main_it_judges_on_and_of_no_other() {
    use driver::red_main::Known;
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let known = |head: &str, passed: bool| Known {
        head: head.to_string(),
        tests: [("a".to_string(), passed)].into(),
        checks: [("lint".to_string(), passed)].into(),
        workflows: Default::default(),
        over_limit: Default::default(),
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let code = format!("Greets the user, in commit {head}.");
    let mut round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    round.lines.on_main = vec![known("an-earlier-head", true), known(&main, false)];
    let usual: std::collections::BTreeMap<String, u64> = [("ci.yml".to_string(), 7)].into();
    round.lines.workflow_times = std::sync::Arc::new(usual.clone());
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    loop {
        if let service::Message::Happened {
            event: engine::Event::Returned { .. },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break;
        }
    }
    let host = &acts.inner.host;
    assert_eq!(
        host.told(),
        [Told {
            known: Some(known(&main, false)),
            red_tests: Vec::new(),
            red_checks: Vec::new(),
            built_on: None,
            workflow_times: usual,
            turns_without_end: Vec::new(),
        }]
    );
}

// The machine of the work's build, which the round was given (`Round.lines.built_on`), reaches the host's stop, which
// the host places the check's runs by: the route from the round to the stop, as the one of what the records know of main
// above. Fails where the stop is built without it, or where a round with none is told one. Well under a second alone: a
// repository on disk and the fake host; no other test holds this field of the round to the stop.
#[tokio::test]
async fn the_checks_host_is_told_the_machine_of_the_works_build_where_the_round_has_one_and_none_where_it_has_none() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let mut told_of = Vec::new();
    for built_on in [Some("nuc".to_string()), None] {
        let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
        let code = format!("Greets the user, in commit {head}.");
        let mut round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
        round.lines.built_on = built_on;
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        acts.give(round, RoundReply::new(WORK, RunId(4), to));
        loop {
            if let service::Message::Happened {
                event: engine::Event::Returned { .. },
                ..
            } = told.recv().await.expect("the round ends")
            {
                break;
            }
        }
        let host = &acts.inner.host;
        told_of.push(host.told().iter().map(|told| told.built_on.clone()).collect::<Vec<_>>());
    }
    assert_eq!(told_of, [vec![Some("nuc".to_string())], vec![None]]);
}

// A merge of a flow that has no check keeps no commit and says nothing of trees: no check judged a commit, so main's new
// head has no result of a check to be given, and the two trees are not compared. Fails where the merge keeps the work's
// head as a commit a check judged, or says the trees are not the same. Well under a second alone, a repository on disk
// and the fake host; no other test holds a merge of a flow with no check.
#[tokio::test]
async fn a_merge_of_a_flow_with_no_check_keeps_no_commit_and_says_nothing_of_trees() {
    let repo = Repo::new("true");
    started(&repo).await;
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    let mut round = merging(&head);
    let mut flow = (*round.flow).clone();
    flow.cells.retain(|cell| cell.act.as_deref() != Some("check"));
    round.flow = Arc::new(flow);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let reply = RoundReply::new(WORK, RunId(5), to);
    let teller = reply.teller();
    let mut stop = Stop::never().hosting(reply.hosting());
    let Ok(Done::HandsIn(came)) = acts.inner.act(&round, &teller, &mut stop).await else {
        panic!("the merge did not hand in");
    };
    assert!(
        acts.inner.host.asked().contains(&Asked::Merge(None)),
        "it merged what the branch holds: {:?}",
        acts.inner.host.asked()
    );
    assert_eq!(merges_said(&mut told), []);
    assert!(came.said.observations.is_empty(), "{:?}", came.said.observations);
}

// The host is told when the check's round began, as the work's records say it: the time of the entry that recorded the
// round, the second of the run's two, so that it finds the runs it asked for before the engine started again, however
// long ago they were made. A round the records do not hold has none.
#[tokio::test]
async fn the_host_is_given_the_time_the_works_records_say_the_checks_round_began() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let acts = acts(
        &repo,
        Fake::new(&main)
            .judges(Ok(Some(Verdict::default())))
            .judges(Ok(Some(Verdict::default()))),
    );
    let code = format!("Greets the user, in commit {head}.");
    let held = |rounds: Vec<decide::Round>| {
        let mut kept = written(&[("code", code.as_str())]);
        kept.records.extend_rounds(rounds);
        kept.moments = vec![
            work::Moment {
                from: decide::Seq(1),
                at: work::Time(1_000),
                launch: None,
                applied: None,
            },
            work::Moment {
                from: decide::Seq(5),
                at: work::Time(5_000),
                launch: None,
                applied: None,
            },
            work::Moment {
                from: decide::Seq(9),
                at: work::Time(9_000),
                launch: None,
                applied: None,
            },
        ]
        .into();
        checking(item("Greet the user"), kept)
    };
    let of_run = |run, at| decide::Round {
        run: RunId(run),
        at: decide::Seq(at),
    };
    // The records of the run 4 hold two rounds, and one of another run between them; a third round of the run, which
    // they do not hold, has no time.
    let rounds = vec![of_run(4, 2), of_run(7, 6), of_run(4, 9)];
    let mut third = held(rounds.clone());
    third.number = 3;
    for round in [held(rounds), third] {
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        acts.give(round, RoundReply::new(WORK, RunId(4), to));
        loop {
            if let service::Message::Happened {
                event: engine::Event::Returned { .. },
                ..
            } = told.recv().await.expect("the round ends")
            {
                break;
            }
        }
    }
    assert_eq!(acts.inner.host.began(), [Some(work::Time(9_000)), None]);
}

// The host's first answer to an act tells the act's round, while it is under way, that the host answered it: the check
// reads main of the host first, and its round is told so before the verdict comes, which may be an hour after, so that
// the acts' wait every work shares ends then and not at the check's end. It is told once for the round. Fails where an
// act tells nothing until it comes back. Well under a second alone: a repository on disk and the fake host, its verdict
// held until the test lets it go.
#[tokio::test]
async fn an_act_tells_its_round_once_the_host_answers_it_while_it_is_still_under_way() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let verdict = Arc::new(Notify::new());
    let host = Fake::new(&main)
        .judges(Ok(Some(Verdict::default())))
        .holding(verdict.clone());
    let acts = acts(&repo, host);
    let code = format!("Greets the user, in commit {head}.");
    let round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    let answered = async {
        loop {
            match told.recv().await.expect("the round goes on") {
                service::Message::Answered { work, run } => break (work, run),
                service::Message::Happened {
                    event: engine::Event::Returned { .. } | engine::Event::Failed { .. },
                    ..
                } => panic!("the round ended before it was told the host answered it"),
                _ => {}
            }
        }
    };
    let answered = tokio::time::timeout(Duration::from_secs(10), answered).await;
    assert_eq!(
        answered.expect("the round is told while the verdict is held"),
        (WORK, RunId(4))
    );
    // Let go, the verdict ends the round, and the round is told nothing more of the host's answers.
    verdict.notify_one();
    let mut again = 0;
    loop {
        match told.recv().await.expect("the round ends") {
            service::Message::Answered { .. } => again += 1,
            service::Message::Happened {
                event: engine::Event::Returned { .. },
                ..
            } => break,
            service::Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => panic!("the check failed: {why}"),
            _ => {}
        }
    }
    assert_eq!(again, 0, "the round is told once");
}

// GitHub's limit on its requests, met by the check's round, only keeps the check from running for now: the round ends as
// one the host kept from running, with what kept it and when it may be asked again as GitHub said, so that the engine
// waits out the reset and counts it toward no pause; a refusal no wait mends is still a failure the owner is told of.
#[tokio::test]
async fn a_check_the_hosts_limit_keeps_from_running_ends_its_round_as_held_with_the_hosts_retry() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let limit = decide::Hindrance {
        obstacle: decide::Obstacle::Limit,
        retry: Some(decide::Retry::In(3600)),
    };
    let refused = Failed::refused("GitHub did not run the check: HTTP 422");
    for (answer, expected) in [
        (
            Failed::held("HTTP 429: rate limit", limit.obstacle, limit.retry),
            (decide::run::Failure::Held, Some(limit)),
        ),
        (refused, (decide::run::Failure::Other, None)),
    ] {
        let acts = acts(&repo, Fake::new(&main).judges(Err(answer)));
        let code = format!("Greets the user, in commit {head}.");
        let round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        acts.give(round, RoundReply::new(WORK, RunId(4), to));
        let failure = tokio::time::timeout(Duration::from_secs(10), async {
            loop {
                match told.recv().await.expect("the round ends") {
                    service::Message::Happened {
                        event: engine::Event::Failed { failure, hindrance, .. },
                        ..
                    } => break (failure, hindrance),
                    service::Message::Happened {
                        event: engine::Event::Returned { .. },
                        ..
                    } => panic!("the round returned"),
                    _ => {}
                }
            }
        })
        .await
        .expect("the round fails");
        assert_eq!(failure, expected);
    }
}

#[test]
fn what_the_host_says_beside_its_verdict_is_written_with_the_check() {
    let checked = Checked {
        commit: "c0ffee".to_string(),
        main: "beef".to_string(),
        failed: None,
        held: None,
        by: None,
        made: false,
        notes: vec!["test: its latest run on this commit passed; its earlier runs on it: failure.".to_string()],
        observations: Vec::new(),
        asks: None,
        asks_owner: None,
        lot: None,
        hold: None,
        landed: false,
        reasons: Default::default(),
    };
    let outputs = vec![
        ("passed".into(), Some(vec!["yes".to_string(), "no".to_string()])),
        ("failures".into(), None),
    ];
    let handed = checked_in(&outputs, &checked, "main", &super::words().check).unwrap();
    assert_eq!(
        handed[0].content,
        "Checked commit c0ffee\n\nThe work's branch was checked against main at beef: it passed.\n\nAlso:\n- test: \
         its latest run on this commit passed; its earlier runs on it: failure."
    );
}

/// The flow of the end-to-end tests with a block of the work's head, which the owner reads.
fn acts_flow_with_head() -> Compiled {
    flow_with_head(false)
}

/// The same flow with a look at whether the commit the check passed lands, which writes `not_landed`, a block the check
/// watches, as the engineer's flow has them.
fn acts_flow_with_look() -> Compiled {
    flow_with_head(true)
}

fn flow_with_head(look: bool) -> Compiled {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
    let mut source = flow::read(&dir).unwrap();
    source.files.insert(
        "blocks/head.toml".to_string(),
        "from = \"head\"\nshown = true\n".to_string(),
    );
    let mut acts = vec!["start", "check", "merge"];
    if look {
        acts.push("landable");
        let order = "order = [\"start\", \"build\", \"check\", \"merge\"]";
        assert!(
            source.flow.contains(order),
            "the flow's order is the one the test changes"
        );
        source.flow = source.flow.replace(
            order,
            "order = [\"start\", \"build\", \"check\", \"landable\", \"merge\"]",
        );
        source.cells.insert(
            "landable".to_string(),
            "title = \"Look at whether the commit lands\"\nkind = \"engine\"\nact = \"landable\"\n\
             requires = { test = \"passed\" }\nwatches = [\"passed\"]\noutputs = [\"not_landed\"]\n"
                .to_string(),
        );
        source.files.insert(
            "blocks/not_landed.toml".to_string(),
            "what = \"That the commit the check passed cannot land as it is.\"\n".to_string(),
        );
        let check = source.cells.get_mut("check").expect("the flow has a check");
        *check = check.replace(
            "watches = [\"code\", \"main\"]",
            "watches = [\"code\", \"main\", \"not_landed\"]",
        );
    }
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = flow::Has {
        sources: names(&["tree", "main", "head", "running"]),
        acts: names(&acts),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

/// The first round of the merge's run 5 of the work as it is kept, whose head's latest version says `head`.
fn merging(head: &str) -> Round {
    round_of(acts_flow_with_head(), "merge", head)
}

/// The first round of run 5 of the cell of this act in the flow, of the work as it is kept, whose head's latest version
/// says `head`.
fn round_of(flow: Compiled, act: &str, head: &str) -> Round {
    let flow = Arc::new(flow);
    let cell = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some(act));
    let mut kept = Work::default();
    let at = kept.tick();
    kept.records.push_written(Written {
        block: "head".into(),
        by: Outsider::Outside,
        matters: true,
        value: None,
        said_to: None,
        exchange: None,
        empty: false,
        at,
    });
    kept.contents.insert(("head".into(), at), head.to_string().into());
    Round {
        ahead: Default::default(),
        work: WORK,
        flow: flow.clone(),
        cell: cell.expect("the flow has the cell of the act").clone(),
        run: RunId(5),
        number: 1,
        given: work::Given::Task,
        item: item("Greet the user"),
        kept: Arc::new(kept),
        lines: Default::default(),
        known_tests: Default::default(),
        account: None,
        named_items: Default::default(),
        project_notice: None,
    }
}

// An act of a work that owes a restore runs nothing where the restore cannot be made, a merge being under way, and
// makes it before it goes on once it can: no act reads or merges a branch that holds the refused change (git's own
// list of the branch's files is the oracle). Fails where the act goes on either way with the file there.
#[tokio::test]
async fn an_act_takes_back_what_is_owed_before_it_runs_and_runs_nothing_where_it_cannot() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let began = run(&place.dir, &["rev-parse", "HEAD"]);
    let agents = commit(&place.dir, "beside.txt", "beside the tests\n");
    let refused = run(&place.dir, &["rev-parse", &format!("{agents}:beside.txt")]);
    let mut round = round_of(acts_flow(), "merge", &agents);
    let kept = Arc::make_mut(&mut round.kept);
    let at = kept.tick();
    kept.restores.push(work::Restore {
        at,
        run: RunId(3),
        round: 1,
        began: Some(began.clone()),
        agents: Some(agents),
        files: vec![work::RestoreFile {
            path: "beside.txt".to_string(),
            from: Some(began),
            refused: Some(refused),
        }],
    });
    commit(&repo.project.repo, "story.txt", "main's\n");
    run(&place.dir, &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    let acts = acts(&repo, Fake::new(&main));
    let ran = async |number: u64| {
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        let mut given = round.clone();
        given.run = RunId(number);
        acts.give(given, RoundReply::new(WORK, RunId(number), to));
        let mut made = false;
        loop {
            match told.recv().await.expect("the round ends") {
                service::Message::HappenedAndKept { event, kept, .. } => {
                    made |= matches!(
                        event,
                        engine::Event::RestoreCame {
                            outcome: work::restores::Outcome::Made,
                            ..
                        }
                    );
                    kept.send(true).expect("the act waits for the answer");
                }
                service::Message::Happened {
                    event: engine::Event::Failed { .. },
                    ..
                } => return (true, made),
                service::Message::Happened {
                    event: engine::Event::Returned { .. },
                    ..
                } => return (false, made),
                _ => {}
            }
        }
    };
    assert_eq!(ran(5).await, (true, false), "the act failed, with nothing made");
    assert_eq!(run(&place.dir, &["ls-files", "beside.txt"]), "beside.txt");
    run(&place.dir, &["merge", "--abort"]);
    assert!(ran(6).await.1, "the restore is made");
    assert_eq!(run(&place.dir, &["ls-files", "beside.txt"]), "");
}

/// What the outside wrote while the round was under way, as the teller said it: each block and its content.
fn written_from_outside(told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<(String, String)> {
    let mut written = Vec::new();
    while let Ok(message) = told.try_recv() {
        if let service::Message::Happened {
            event:
                engine::Event::Wrote {
                    block,
                    by: Outsider::Outside,
                    content,
                    ..
                },
            ..
        } = message
        {
            written.push((block.to_string(), content));
        }
    }
    written
}

// A commit made after the check passed and before the merge moves the work's head: the merge reads it as the check
// does, writes it from outside and fails in passing, asking the host nothing, so that the review and the check run on
// it first. Refused for the branch it moved, the merge stopped the work for the owner, and letting it on refused it
// again, as nothing ran the check on it. A head that did not move lets the merge go on to what the check passed.
#[tokio::test]
async fn a_head_moved_since_the_check_fails_the_merge_in_passing_and_is_written_from_outside() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let checked = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let after = commit(&place.dir, "weather.txt", "Sunny.\n");
    let acts = acts(&repo, Fake::new(&main));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let merged = acts.inner.act(&merging(&checked), &teller, &mut Stop::never()).await;
    let Err(failed) = merged else {
        panic!("the merge went on over a head the check did not pass");
    };
    let said = fill(&super::words().merge.unreviewed, &[("head", &after)]);
    assert_eq!(failed, Failed::passing(said));
    assert_eq!(written_from_outside(&mut told), [("head".to_string(), after.clone())]);
    assert!(
        !(acts.inner.host.asked().iter()).any(|a| matches!(a, Asked::Merge(_))),
        "the host is asked to merge nothing"
    );
    // Its head as its latest version says it, the merge goes on to what the check passed, which here is nothing.
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let merged = acts.inner.act(&merging(&after), &teller, &mut Stop::never()).await;
    let Err(failed) = merged else {
        panic!("the merge went on with no check that passed");
    };
    assert_ne!(failed.kind, Some(decide::run::Failure::Passing), "{failed:?}");
    assert!(failed.why.contains("latest check did not pass"), "{failed:?}");
    assert_eq!(written_from_outside(&mut told), Vec::new());
}

/// The round as [`merging`] gives it, its head at the commit, where the work's latest check, a run before it, passed
/// that commit, writing in its choice what the check writes there.
fn merging_checked(checked: &str) -> Round {
    checked_before(merging(checked), checked)
}

/// The round with the work's latest check, a run before it, having passed the commit.
fn checked_before(mut round: Round, checked: &str) -> Round {
    let mut kept = (*round.kept).clone();
    let check = (round.flow.cells.iter()).find(|cell| cell.act.as_deref() == Some("check"));
    let run = RunId(4);
    let at = kept.tick();
    kept.records.push_started(decide::Started {
        run,
        cell: check.expect("the flow has a check").id.clone(),
        at,
        because: Vec::new(),
        basis: std::collections::BTreeMap::new(),
    });
    let words = super::words().check;
    let at = kept.tick();
    kept.records.push_finished(Finished {
        run,
        at,
        writes: vec![decide::Write {
            block: "passed".into(),
            meaning_unchanged: false,
            value: Some(words.values.passed.clone()),
            empty: false,
        }],
        dealt_with: None,
        waits_for: None,
        waits_for_questions: None,
    });
    let said = fill(&words.first, &[("commit", checked)]);
    kept.contents.insert(("passed".into(), at), said.into());
    round.kept = Arc::new(kept);
    round
}

// A merge that cannot read the work's branch fails its round with what the read found, as the check does, and asks the
// host nothing, though the work's latest check passed the commit: going on, it took a head nobody read for one that had
// not moved, and merged. Well under a second alone: a repository on disk and the fake host; no other test holds the
// merge to a read that fails.
#[tokio::test]
async fn a_merge_that_cannot_read_the_works_branch_fails_its_round_as_the_check_does() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let checked = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let round = merging_checked(&checked);
    let passing = passed(&round.flow, &round.kept, &super::words().check);
    assert_eq!(
        passing,
        Ok(Some(checked.clone())),
        "the work's latest check passed the commit"
    );
    // The branch is gone, as where a person deleted it.
    run(&repo.project.repo, &["update-ref", "-d", &place.reference()]);
    let acts = acts(&repo, Fake::new(&main));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let merged = acts.inner.act(&round, &teller, &mut Stop::never()).await;
    let Err(failed) = merged else {
        panic!("the merge went on over a branch it could not read");
    };
    assert!(failed.why.contains(&place.reference()), "{failed:?}");
    assert_eq!(written_from_outside(&mut told), Vec::new());
    assert!(
        !(acts.inner.host.asked().iter()).any(|a| matches!(a, Asked::Merge(_))),
        "the host is asked to merge nothing"
    );
}

/// The merges the round said it made among what was said through the channel, each as the commit the check judged and
/// the commit the merge landed.
fn merges_said(told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<(String, String)> {
    let mut merged = Vec::new();
    while let Ok(message) = told.try_recv() {
        if let service::Message::Happened {
            event: engine::Event::Merged { checked, commit },
            ..
        } = message
        {
            merged.push((checked, commit));
        }
    }
    merged
}

/// Merges the commit the work's check passed, as the fake host lands `landed` on main for it: the engine's merge act on
/// the round, with what it said through the channel, and what the round says beside its work.
async fn merged_as(repo: &Repo, checked: &str, landed: &str) -> (Vec<(String, String)>, Vec<Arc<str>>) {
    let acts = acts(repo, Fake::new(landed));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let reply = RoundReply::new(WORK, RunId(5), to);
    let teller = reply.teller();
    let mut stop = Stop::never().hosting(reply.hosting());
    let Ok(Done::HandsIn(came)) = acts.inner.act(&merging_checked(checked), &teller, &mut stop).await else {
        panic!("the merge did not hand in");
    };
    (merges_said(&mut told), came.said.observations)
}

// A merge that lands a commit with the tree of the commit the check passed says both commits, so that the work keeps
// them and main's new head has what the check found of the commit it judged; a merge that lands another tree, as one
// that came with a change of main's the check did not judge, says neither, and the round says why in an observation.
// Well under a second alone each way, a repository on disk and the fake host; no other test holds the merge to the
// trees of its commits.
#[tokio::test]
async fn a_merge_says_the_commits_it_landed_and_the_check_judged_only_where_their_trees_are_the_same() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let checked = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    // As a squash merge lands it: one commit on main's head holding the tree of the commit the check passed.
    let tree = run(&repo.project.repo, &["rev-parse", &format!("{checked}^{{tree}}")]);
    let squashed = run(
        &repo.project.repo,
        &["commit-tree", &tree, "-p", &main, "-m", "Greet the user"],
    );
    let (merged, observations) = merged_as(&repo, &checked, &squashed).await;
    assert_eq!(merged, [(checked.clone(), squashed)]);
    assert!(observations.is_empty(), "{observations:?}");
    // Main's own head has not the tree the check judged, which added a file.
    let (merged, observations) = merged_as(&repo, &checked, &main).await;
    assert_eq!(merged, []);
    let said = fill(
        &super::words().merge.different_tree,
        &[("main", "main"), ("checked", &checked), ("commit", &main)],
    );
    assert_eq!(observations, [Arc::<str>::from(said)]);
    // A commit the repository does not hold has no tree to compare: the merge says so, and keeps nothing.
    let unknown = "0".repeat(40);
    let (merged, observations) = merged_as(&repo, &checked, &unknown).await;
    assert_eq!(merged, []);
    assert_eq!(observations.len(), 1, "{observations:?}");
    assert!(
        observations[0].starts_with(&format!(
            "The trees of {unknown}, which the merge landed on main, and of {checked}"
        )),
        "{observations:?}"
    );
}

/// The work started, with an agent's merge of main on its branch whose two parents each changed `greeting.txt`, and a
/// merge driver of this program named in the repository's attributes: the read of the work's head works that merge out
/// with `merge-tree`, which runs the driver the configuration names. Gives main's head.
fn merged_by_hand_with_a_driver(repo: &Repo, program: &std::path::Path) -> String {
    let place = repo.place(WORK);
    commit(&place.dir, "greeting.txt", "Hello, you.\n");
    let main = commit(&repo.project.repo, "greeting.txt", "Good day.\n");
    run(&place.dir, &["merge", "-q", "-s", "ours", "-m", "Take main in", "main"]);
    std::fs::write(repo.project.repo.join(".git/info/attributes"), "* merge=x\n").unwrap();
    crate::git::tests::marking(program, &repo.data.join("driver-ran"));
    main
}

// The merge reads the work's head before it merges, which works out the agent's merge of main with `merge-tree` and so
// runs a merge driver the configuration names: the configuration is refused before the read, and the driver does not
// run.
#[tokio::test]
async fn a_merge_driver_named_before_the_merge_refuses_its_read_of_the_head() {
    let repo = Repo::new("true");
    started(&repo).await;
    let program = repo.data.join("driver");
    let main = merged_by_hand_with_a_driver(&repo, &program);
    run(
        &repo.project.repo,
        &["config", "merge.x.driver", &program.display().to_string()],
    );
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let acts = acts(&repo, Fake::new(&main));
    let (to, _told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let merged = acts.inner.act(&merging(&head), &teller, &mut Stop::never()).await;
    assert!(!repo.data.join("driver-ran").exists(), "the merge driver was run");
    let Err(refused) = merged else {
        panic!("the merge went on");
    };
    assert!(refused.why.contains("merge.x.driver"), "{refused:?}");
}

// After the host's verdict, which may take long, the check reads the work's head again, which works out the agent's
// merge of main with `merge-tree` and so runs a merge driver the configuration names. A driver named while the host
// judged refuses that read, and does not run.
#[tokio::test]
async fn a_merge_driver_named_while_the_host_judges_refuses_the_checks_last_read_of_the_head() {
    let repo = Repo::new("true");
    started(&repo).await;
    let program = repo.data.join("driver");
    let main = merged_by_hand_with_a_driver(&repo, &program);
    let host = super::tests::WritesAProgram {
        fake: Fake::new(&main).judges(Ok(Some(Verdict::default()))),
        repo: repo.project.repo.clone(),
        key: "merge.x.driver",
        program,
        at: super::tests::NamesAt::Judging,
    };
    let acts = Acts::new(
        Arc::new(host),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
    .declared_by(designed());
    let mut round = checking(item("Greet the user"), Work::default());
    let flow = Arc::new(acts_flow_with_head());
    round.cell = (flow.cells.iter())
        .find(|cell| cell.act.as_deref() == Some("check"))
        .expect("the flow has a check")
        .clone();
    round.flow = flow;
    let (to, _told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(4), to).teller();
    let checked = acts.inner.act(&round, &teller, &mut Stop::never()).await;
    assert!(!repo.data.join("driver-ran").exists(), "the merge driver was run");
    let Err(refused) = checked else {
        panic!("the check went on");
    };
    assert!(refused.why.contains("merge.x.driver"), "{refused:?}");
}

// The line a round's act is stopped at is the cell's own, and the check and the check before a work's turn are stopped by
// none: they wait for the project's CI, whose tests have a line of their own, and a check stopped would have its run
// dispatched again.
#[test]
fn the_line_an_act_is_stopped_at_is_the_line_of_its_cell_and_what_waits_for_ci_has_none() {
    let mut merge = merging("abc");
    assert_eq!(act_limit(&merge), None, "a cell with too short a history has no line");
    merge.lines.act_time = Some(1_500.2);
    assert_eq!(act_limit(&merge), Some((Duration::from_millis(1_501), 0)));
    merge.lines.act_time = Some(0.0);
    assert_eq!(act_limit(&merge), None, "a line at nothing is no line");
    merge.lines.act_time = Some(f64::NAN);
    assert_eq!(act_limit(&merge), None);
    let mut check = checking(item("Greet the user"), Work::default());
    check.lines.act_time = Some(1_500.0);
    assert_eq!(act_limit(&check), None, "the check waits for CI");
    let mut after = after_failures(check, 3);
    after.lines.act_time = Some(1_500.0);
    assert_eq!(act_limit(&after), None, "the check has no limit on any try");
    after.cell.act = Some("precheck".to_owned());
    assert_eq!(act_limit(&after), None, "the check before the turn waits for CI too");
}

// A try of an act is let run one more line than the try before it, so that an act whose cell got slower is not stopped
// at the same line on every try: the line, and one more for each failure in passing before it, in a row. Fails where
// every try has the line alone.
#[test]
fn each_try_of_an_act_after_a_failure_in_passing_is_let_run_one_line_longer() {
    assert_eq!(limit_of(100.0, 0), Duration::from_millis(100));
    assert_eq!(limit_of(100.0, 1), Duration::from_millis(200));
    assert_eq!(limit_of(100.0, 2), Duration::from_millis(300));
    assert_eq!(
        limit_of(100.0, 8),
        Duration::from_millis(900),
        "the ninth try, the last before the pause"
    );
    assert_eq!(
        limit_of(100.2, 1),
        Duration::from_millis(202),
        "the line is taken up to the millisecond first"
    );
    assert_eq!(
        limit_of(f64::MAX, u32::MAX),
        Duration::from_millis(u64::MAX),
        "no overflow"
    );
}

/// The round as its run's `failures`+1th try: the work it is kept with holds the rounds before it, each failed in
/// passing, and its own, which has returned nothing.
fn after_failures(mut round: Round, failures: usize) -> Round {
    let mut kept = (*round.kept).clone();
    for i in 1..=failures + 1 {
        let at = kept.tick();
        kept.records.push_rounds(decide::Round { run: round.run, at });
        if i <= failures {
            kept.back.insert(
                (round.run, i),
                work::Back::Failed {
                    why: "the act did not end".to_string(),
                    failure: decide::run::Failure::Passing,
                    resets: None,
                    hindrance: None,
                    outside: Vec::new(),
                }
                .into(),
            );
        }
    }
    round.number = failures + 1;
    round.kept = Arc::new(kept);
    round
}

// The round of the third try, the two before it having failed in passing, is stopped at three lines, not at the line
// alone, and says which try it is. Fails where the limit does not grow with the tries: it is stopped at the line, a
// third of the time. The line is 25 milliseconds, so that three lines are well under the 0.2 seconds one test may take
// beside the repository on disk and the fake host.
#[tokio::test]
async fn the_third_try_of_a_round_whose_act_does_not_end_is_stopped_at_three_lines() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let checked = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main).stuck());
    let mut round = after_failures(merging_checked(&checked), 2);
    round.lines.act_time = Some(25.0);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let began = std::time::Instant::now();
    acts.give(round, RoundReply::new(WORK, RunId(5), to));
    let why = loop {
        if let service::Message::Happened {
            event: engine::Event::Failed { why, .. },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break why;
        }
    };
    assert!(
        began.elapsed() >= Duration::from_millis(75),
        "stopped at {:?}",
        began.elapsed()
    );
    assert!(why.contains("try number 3"), "{why}");
}

// A round of an act that waits for no CI run, whose own step runs past the line of what the rounds of its cell took
// before, is stopped and fails in passing, saying so, and lets go of the project's repository, so that the wait of the
// others for it ends. Fails where the round has no limit, and holds the repository for ever. Well under a second alone: a
// repository on disk and a fake host whose merge does not end; the line is a tenth of a second.
#[tokio::test]
async fn a_merge_round_past_the_line_of_its_cells_history_is_stopped_fails_in_passing_and_lets_go_of_the_repository() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let checked = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main).stuck());
    let mut round = merging_checked(&checked);
    round.lines.act_time = Some(100.0);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(5), to));
    let (failure, why, stopped) = loop {
        if let service::Message::Happened {
            event:
                engine::Event::Failed {
                    failure,
                    why,
                    stopped_after_ms,
                    ..
                },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break (failure, why, stopped_after_ms);
        }
    };
    assert_eq!(failure, decide::run::Failure::Passing);
    assert_eq!(stopped, Some(100), "the limit that stopped it is said");
    assert!(why.contains("the merge did not end within 100 milliseconds"), "{why}");
    assert!(acts.inner.repository.try_lock().is_ok(), "the repository is let go");
}

// The same limit stops the round of another act that waits for no CI run: `start`, whose read of main's head does not end,
// fails in passing saying so. Fails where the limit is put in the arm of the merge alone.
#[tokio::test]
async fn a_round_of_the_act_that_starts_a_work_is_stopped_at_the_line_of_its_cells_history_too() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main).stuck());
    let mut round = starting(item("Greet the user"));
    round.lines.act_time = Some(100.0);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(1), to));
    let why = loop {
        if let service::Message::Happened {
            event: engine::Event::Failed { why, .. },
            ..
        } = told.recv().await.expect("the round ends")
        {
            break why;
        }
    };
    assert!(why.contains("the start did not end within 100 milliseconds"), "{why}");
}

// Rounds of the acts that work in the project's repository, held behind another act that works there far past the line of
// their cells, are not stopped: each goes on once the repository is free, and the time it waited is kept with its end, so
// that the history of its cell takes the round's time without it. Fails where a round's wait for the repository counts as
// its own time, which stopped the looks of the works that waited one behind another as main moved. The clock is stopped
// while they wait; the acts then run git in a repository on disk, well under a second in all.
#[tokio::test]
async fn rounds_that_wait_for_the_repository_past_their_line_are_not_stopped() {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let checked = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let acts = acts(&repo, Fake::new(&main));
    let mut looks = merging("abc");
    looks.cell.act = Some("mergeable".to_string());
    let lands = checked_before(round_of(acts_flow_with_look(), "landable", &checked), &checked);
    let rounds = [looks.clone(), looks, lands, starting(item("Greet the user"))];
    let of = rounds.len();
    let held = acts.inner.repository.lock().await;
    tokio::time::pause();
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    for (mut round, run) in rounds.into_iter().zip(11..) {
        round.run = RunId(run);
        round.lines.act_time = Some(60_000.0);
        acts.give(round, RoundReply::new(WORK, RunId(run), to.clone()));
    }
    tokio::time::sleep(Duration::from_secs(600)).await;
    // The acts run git from here on, which a stopped clock would time out.
    tokio::time::resume();
    drop(held);
    let mut waited = Vec::new();
    while waited.len() < of {
        if let service::Message::Happened { event, .. } = told.recv().await.expect("each round ends") {
            match event {
                engine::Event::Returned { came, .. } => waited.push(came.waited),
                engine::Event::Failed { why, .. } => panic!("a round that waited was stopped: {why}"),
                _ => {}
            }
        }
    }
    assert!(
        waited.iter().all(|ms| ms.is_some_and(|ms| ms >= 600_000)),
        "each round's wait is kept with its end: {waited:?}"
    );
}

/// What the round of the look at whether the commit lands hands in, after the work's check passed `checked`: the blocks
/// it wrote, each with its content.
async fn what_the_landing_look_hands_in(repo: &Repo, main: &str, checked: &str) -> Vec<(String, String)> {
    let acts = acts(repo, Fake::new(main));
    let round = checked_before(round_of(acts_flow_with_look(), "landable", checked), checked);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(5), to));
    let came = loop {
        match told.recv().await.expect("the round ends") {
            service::Message::Happened {
                event: engine::Event::Returned { came, .. },
                ..
            } => break came,
            service::Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => panic!("the look failed: {why}"),
            _ => {}
        }
    };
    (came.writes.iter())
        .map(|h| (h.block.to_string(), h.content.clone()))
        .collect()
}

// The look at whether the commit lands writes, into the block the check watches, that the commit the check passed
// cannot land where main's head is not its first parent: here the work's head, a commit on the work's earlier commit,
// which is what a check of an engine before the commit to land was made outside the branch passed, with main as it was.
// It writes nothing for a commit made on main's head, which lands. Fails where the act is not carried out (the round
// fails) or writes nothing in the first case, or writes in the second. Well under a second alone: a repository on disk
// and the fake host.
#[tokio::test]
async fn the_look_before_the_merge_says_that_a_commit_not_made_on_mains_head_cannot_land_and_nothing_of_one_that_can() {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let first = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let second = commit(&place.dir, "welcome.txt", "Welcome.\n");
    assert_ne!(run(&repo.project.repo, &["rev-parse", &format!("{second}^")]), main);
    let written = what_the_landing_look_hands_in(&repo, &main, &second).await;
    let says = fill(
        &super::words().landable.text,
        &[("main", "main"), ("head", main.as_str()), ("checked", second.as_str())],
    );
    assert_eq!(written, [("not_landed".to_string(), says)]);
    // The commit the check makes lands on main's head: the first commit's tree, made on main.
    let lands = run(
        &repo.project.repo,
        &[
            "commit-tree",
            &format!("{first}^{{tree}}"),
            "-p",
            &main,
            "-m",
            "Land the work",
        ],
    );
    assert_eq!(what_the_landing_look_hands_in(&repo, &main, &lands).await, []);
}

// The check's round is not stopped at the line of its cell, though the line is a millisecond: it hands in what it found.
// Fails where the check is given the limit the other acts are. Well under a second alone: a repository on disk and the
// fake host.
#[tokio::test]
async fn the_checks_round_is_not_stopped_at_the_line_of_its_cells_history() {
    let repo = Repo::new("true");
    started(&repo).await;
    let head = run(&repo.project.repo, &["rev-parse", &repo.place(WORK).reference()]);
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    let code = format!("Greets the user, in commit {head}.");
    let mut round = checking(item("Greet the user"), written(&[("code", code.as_str())]));
    round.lines.act_time = Some(1.0);
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to));
    loop {
        match told.recv().await.expect("the round ends") {
            service::Message::Happened {
                event: engine::Event::Returned { .. },
                ..
            } => break,
            service::Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => panic!("the check was stopped: {why}"),
            _ => {}
        }
    }
}

// A work cancelled and reopened has its branch, with a commit of its own, and no worktree. Its start writes that
// branch's files without the repository, as a new work's does, and asks the host to take up its pull request without
// taking the repository again: what waits behind it is given the repository before the files are written, and the start
// ends while that still holds it. Fails where the files of a branch there already are written holding the repository,
// and, by not ending, where the start takes the repository again after letting it go.
#[tokio::test]
async fn a_start_of_a_reopened_work_writes_and_reopens_without_the_repository() {
    let repo = Repo::new("true");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let place = repo.place(WORK);
    git::start(&repo.project, &place, "main", "main", ())
        .await
        .expect("the work starts");
    let own = commit(&place.dir, "farewell.txt", "Bye.\n");
    git::remove(&repo.project, &place)
        .await
        .expect("the worktree is taken away");
    let (host, lock, stop) = (Fake::new(&main), Mutex::new(()), Stop::never());
    let branched = Branch {
        work: WORK,
        item: ItemNumber(36),
        title: "Greet the user",
        about: "",
        place: &place,
        continues: None,
        batch: false,
    };
    let starting = start(&repo.project, &host, &branched, &lock, &stop);
    let both = started_and_listed(starting, &lock, &repo.project.repo);
    let (started, listed) = tokio::time::timeout(std::time::Duration::from_secs(20), both)
        .await
        .expect("the start ends while another holds the repository");
    assert!(started.expect("the work starts").kept);
    assert!(listed.contains("locked initializing"), "{listed}");
    assert!(host.asked().contains(&Asked::Reopen(place.branch.clone())));
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), own);
    assert!(
        place.dir.join("farewell.txt").is_file(),
        "the branch's file is not written"
    );
    assert_eq!(run(&place.dir, &["status", "--porcelain"]), "");
}

/// The flow of the acts with the work's head and both lists of changed files, a review that watches the lists and a
/// check that watches them too and waits for the review's yes.
fn acts_flow_with_lists() -> Compiled {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/real/flow");
    let mut source = flow::read(&dir).unwrap();
    let head = "from = \"head\"\nshown = true\n".to_string();
    source.files.insert("blocks/head.toml".to_string(), head);
    for name in ["expected_files", "protected_reasons"] {
        let data = std::fs::read_to_string(crate::acts::flows().join(format!("data/{name}.toml"))).unwrap();
        source.files.insert(format!("blocks/{name}.toml"), data);
    }
    let verdict = "values = [\"yes\", \"no\"]\n".to_string();
    source.files.insert("blocks/review_ok.toml".to_string(), verdict);
    let lot = std::fs::read_to_string(crate::acts::flows().join("data/lot.toml")).unwrap();
    source.files.insert("blocks/lot.toml".to_string(), lot);
    let order = "\"build\", \"check\"";
    assert!(
        source.flow.contains(order),
        "the flow's order is the one the test changes"
    );
    source.flow = source.flow.replace(order, "\"build\", \"review\", \"check\"");
    let review = concat!(
        "title = \"Review\"\nkind = \"agent\"\nline = \"engineer\"\ntask = \"Judge the reasons.\"\n",
        "watches = [\"expected_files\", \"protected_reasons\"]\noutputs = [\"review_ok\"]\n\n",
        "[kinds]\nexpected_files = \"latest\"\nprotected_reasons = \"latest\"\n",
    );
    source.cells.insert("review".to_string(), review.to_string());
    let check = source.cells.get_mut("check").expect("the flow has a check");
    let watches = "watches = [\"code\", \"main\"]";
    assert!(check.contains(watches));
    let listed = "watches = [\"code\", \"main\", \"expected_files\", \"protected_reasons\"]";
    *check = format!(
        "requires = {{ review_ok = \"yes\" }}\n{}",
        check.replacen(watches, listed, 1)
    );
    let names = |names: &[&str]| names.iter().map(|n| n.to_string()).collect();
    let has = flow::Has {
        sources: names(&[
            "tree",
            "main",
            "head",
            "running",
            "ahead",
            "precheck",
            "lot",
            "expected_files",
            "protected_reasons",
        ]),
        acts: names(&["start", "check", "merge"]),
        ..Default::default()
    };
    flow::compile(&source, &has).unwrap()
}

/// The declaration that names a protected file and a directory of expected values.
fn listing() -> Arc<service::Swap<super::Protecting>> {
    service::Swap::new(super::Protecting {
        tree: "design/".to_string(),
        paths: vec!["AGENTS.md".to_string()],
        expected: vec!["data/".to_string()],
        words: Some(crate::acts::asks().protected),
        ..Default::default()
    })
}

/// A started work whose main holds an expected value and a protected file, and whose branch changes this one of them:
/// its repository and its head.
async fn changing(file: &str) -> (Repo, String) {
    let repo = Repo::new("true");
    std::fs::create_dir_all(repo.project.repo.join("data")).unwrap();
    commit(&repo.project.repo, "data/a.txt", "one\n");
    commit(&repo.project.repo, "AGENTS.md", "one\n");
    started(&repo).await;
    let head = commit(&repo.place(WORK).dir, file, "two\n");
    (repo, head)
}

/// An entry of the outside's write of the block at the next place of the work, with what it says.
pub(crate) fn write_outside(kept: &mut Work, block: &str, content: &str) -> decide::Seq {
    write_as(kept, block, content, None)
}

fn write_valued(kept: &mut Work, block: &str, content: &str, value: &str) -> decide::Seq {
    write_as(kept, block, content, Some(value))
}

fn write_as(kept: &mut Work, block: &str, content: &str, value: Option<&str>) -> decide::Seq {
    let at = kept.tick();
    kept.records.push_written(Written {
        block: block.into(),
        by: Outsider::Outside,
        matters: true,
        value: value.map(String::from),
        said_to: None,
        exchange: None,
        empty: false,
        at,
    });
    kept.contents.insert((block.into(), at), content.into());
    at
}

/// The first round of run 5 of the cell of this act, of the work as it is kept with the head written to it.
pub(crate) fn listed_round(act: &str, mut kept: Work, head: &str) -> Round {
    write_outside(&mut kept, "head", head);
    let at = kept.tick();
    kept.records.push_rounds(decide::Round { run: RunId(5), at });
    kept.moments.push(work::Moment {
        from: at,
        at: Time(1_765_000_000_000),
        launch: None,
        applied: None,
    });
    let flow = Arc::new(acts_flow_with_lists());
    let cell = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some(act));
    Round {
        ahead: Default::default(),
        work: WORK,
        flow: flow.clone(),
        cell: cell.expect("the flow has the cell of the act").clone(),
        run: RunId(5),
        number: 1,
        given: work::Given::Task,
        item: item("Greet the user"),
        kept: Arc::new(kept),
        lines: Default::default(),
        known_tests: Default::default(),
        account: None,
        named_items: Default::default(),
        project_notice: None,
    }
}

/// The lists a round said were written while it was under way, each block and its content.
fn lists_told(told: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>) -> Vec<(String, String)> {
    let mut lists = Vec::new();
    while let Ok(message) = told.try_recv() {
        let service::Message::Happened { event, .. } = message else {
            continue;
        };
        let (block, content) = match event {
            engine::Event::Wrote { block, content, .. } => (block, content),
            engine::Event::WroteForRound { block, content, .. } => (block, content),
            _ => continue,
        };
        let block = block.to_string();
        if ["expected_files", "protected_reasons"].contains(&block.as_str()) {
            lists.push((block, content));
        }
    }
    lists
}

/// The work with a run of the review that was told each of these lists as it now says and dealt with it.
fn reviewed_lists(mut kept: Work, lists: &[(String, String)]) -> Work {
    let mut basis = std::collections::BTreeMap::new();
    for (block, content) in lists {
        let at = write_outside(&mut kept, block, content);
        basis.insert(BlockId::from(block.as_str()), Some(at));
    }
    let at = kept.tick();
    let dealt_with = basis.keys().cloned().collect();
    kept.records.push_started(decide::Started {
        run: RunId(6),
        cell: "review".into(),
        at,
        because: Vec::new(),
        basis,
    });
    let at = kept.tick();
    kept.records.push_finished(decide::Finished {
        run: RunId(6),
        at,
        writes: Vec::new(),
        dealt_with: Some(dealt_with),
        waits_for: None,
        waits_for_questions: None,
    });
    kept
}

/// What the check or merge of the round comes to with the fake host, the lists it told and what it asked the host.
async fn act_on(repo: &Repo, round: &Round) -> (Result<Done, Failed>, Vec<(String, String)>, Vec<Asked>) {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let acts = acts(repo, Fake::new(&main).judges(Ok(Some(Verdict::default())))).declared_by(listing());
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let done = acts.inner.act(round, &teller, &mut Stop::never()).await;
    (done, lists_told(&mut told), acts.inner.host.asked())
}

/// Whether the host was asked for a verdict or a merge; a read of the head of main it answers either way.
fn judged_by_host(asked: &[Asked]) -> bool {
    (asked.iter()).any(|a| matches!(a, Asked::Verdict(_) | Asked::Merge(_)))
}

/// Holds the check and the merge to the list the check's own read writes: neither asks the host anything while the
/// review has not dealt with it, and the check runs in full once it has. Gives what the last check came to.
async fn held_until_reviewed(repo: &Repo, kept: impl Fn() -> Work, head: &str, list: (&str, &str)) -> Done {
    let words = super::words();
    let written = vec![(list.0.to_string(), list.1.to_string())];
    let (checked, told, asked) = act_on(repo, &listed_round("check", kept(), head)).await;
    assert_eq!(told, written);
    let why = words.check.found.unreviewed_reasons.clone();
    assert_eq!(checked.err(), Some(Failed::passing(why)));
    assert!(
        !judged_by_host(&asked),
        "the check asks the host for no verdict: {asked:?}"
    );
    let (merged, told, asked) = act_on(repo, &listed_round("merge", kept(), head)).await;
    assert_eq!(told, written);
    let why = words.merge.unreviewed_reasons.clone();
    assert_eq!(merged.err(), Some(Failed::passing(why)));
    assert!(!judged_by_host(&asked), "the host is asked to merge nothing: {asked:?}");
    let seen = reviewed_lists(kept(), &written);
    let (checked, told, asked) = act_on(repo, &listed_round("check", seen, head)).await;
    assert_eq!(
        told, written,
        "each read tells the list as it says; the engine makes no version of the same"
    );
    assert!(judged_by_host(&asked), "the check runs: {asked:?}");
    checked.expect("the check hands in")
}

/// What a return keeps that gave this reason for the change of `data/a.txt` at the head.
async fn explaining(repo: &Repo, head: &str) -> work::Back {
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let change = crate::file_changes::change(&repo.place(WORK), &main, head, &["data/".to_string()])
        .await
        .unwrap();
    let explained = work::Explained {
        why: "The plan says two.".to_string(),
        told: serde_json::to_string(&change.files[0].told).unwrap(),
        worktree: None,
    };
    work::Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: Default::default(),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: Vec::new(),
        expected: [("data/a.txt".to_string(), explained)].into(),
        protected_reasons: Default::default(),
        branch_tree: None,
    }
}

const LISTED_EXPECTED: &str = "`data/a.txt`: The plan says two.";

// The reason of an expected value, listed by the check's own first read: the check and the merge wait for the review.
// Fails where only the head is compared with what the judges consumed.
#[tokio::test]
async fn the_check_and_the_merge_wait_for_the_review_of_a_reason_of_an_expected_value() {
    let (repo, head) = changing("data/a.txt").await;
    let back = Arc::new(explaining(&repo, &head).await);
    let kept = || {
        let mut kept = written(&[("code", "Says two.")]);
        crate::reasons::tests::came_back(&mut kept, RunId(3), back.clone());
        kept
    };
    held_until_reviewed(&repo, kept, &head, ("expected_files", LISTED_EXPECTED)).await;
}

// A writer that stopped applying left a protected change with no reason: no list is written and the check asks the
// owner. Once the owner lets it merge, the list says no reason was given, the check and the merge wait for the review,
// and the check that follows asks the owner nothing again.
#[tokio::test]
async fn a_protected_change_with_no_reason_is_listed_and_reviewed_once_the_owner_lets_it_merge() {
    let (repo, head) = changing("AGENTS.md").await;
    let unasked = listed_round("check", written(&[("code", "Says two.")]), &head);
    let (first, told, asked) = act_on(&repo, &unasked).await;
    assert_eq!(told, [], "a change not let merge and with no reason is not listed");
    assert!(!judged_by_host(&asked), "the owner is asked before the host: {asked:?}");
    let Ok(Done::HandsIn(came)) = first else {
        panic!("the check does not ask: {:?}", first.err());
    };
    let question = came.engine.first().expect("the owner is asked").clone();
    let merges = crate::acts::asks().protected.merges;
    // The check's return keeps that the change has no reason, beside the question, as the engine keeps it.
    let unreasoned = work::Back::Returned {
        dealt_with: Vec::new(),
        handed: Vec::new(),
        asks: Vec::new(),
        found: Vec::new(),
        said: Default::default(),
        engine: Vec::new(),
        waits_for: None,
        read: Vec::new(),
        seen: Vec::new(),
        expected: Default::default(),
        protected_reasons: Box::new(came.protected_reasons),
        branch_tree: None,
    };
    let unreasoned = Arc::new(unreasoned);
    let kept = || {
        let mut kept = crate::protected::tests::asked_with(question.clone(), Some(merges));
        crate::reasons::tests::came_back(&mut kept, RunId(3), unreasoned.clone());
        write_outside(&mut kept, "code", "Says two.");
        kept
    };
    let list = ("protected_reasons", "`AGENTS.md`: No reason was given for this change.");
    let Done::HandsIn(came) = held_until_reviewed(&repo, kept, &head, list).await else {
        panic!("the check hands nothing in");
    };
    assert!(
        came.engine.is_empty(),
        "the owner is not asked again: {:?}",
        came.engine
    );
}

/// Writes into the work a run of the check that passed this commit.
fn passed_check(kept: &mut Work, commit: &str, main: &str) {
    let words = super::words().check;
    let run = RunId(2);
    let at = kept.tick();
    kept.records.push_started(decide::Started {
        run,
        cell: "check".into(),
        at,
        because: Vec::new(),
        basis: Default::default(),
    });
    let at = kept.tick();
    kept.records.push_finished(decide::Finished {
        run,
        at,
        writes: vec![decide::Write {
            block: "passed".into(),
            meaning_unchanged: false,
            value: Some(words.values.passed.clone()),
            empty: false,
        }],
        dealt_with: None,
        waits_for: None,
        waits_for_questions: None,
    });
    let places = [("commit", commit), ("main", main), ("head", commit)];
    kept.contents
        .insert(("passed".into(), at), flow::agents::fill(&words.first, &places).into());
}

/// A round of the merge of this work of a lot of the two, its check passed on this commit, the head it holds.
fn lot_round(work: WorkNumber, mut kept: Work, commit: &str, main: &str) -> Round {
    write_outside(&mut kept, "lot", "Checked and merged together, in this order: W1, W2.");
    passed_check(&mut kept, commit, main);
    let mut round = listed_round("merge", kept, commit);
    round.work = work;
    round
}

// In a lot, a later work's commit is made on an earlier one's. While the earlier work has a reason the review has not
// dealt with, its round is refused before it joins the lot, so that nothing of the lot is pushed; once the review has
// seen it, both land by one push.
#[tokio::test]
async fn a_lot_does_not_land_while_an_earlier_work_of_it_has_a_reason_the_review_has_not_seen() {
    let (repo, first) = changing("data/a.txt").await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let second = {
        let place = repo.place(WorkNumber(2));
        let branch = Branch {
            work: WorkNumber(2),
            item: store::ItemNumber(37),
            title: "Say goodbye",
            about: "",
            place: &place,
            continues: None,
            batch: false,
        };
        let host = Fake::new(&main);
        start(&repo.project, &host, &branch, &Mutex::new(()), &Stop::never())
            .await
            .expect("the work starts");
        run(&place.dir, &["reset", "-q", "--hard", &first]);
        commit(&place.dir, "second.txt", "Two.\n")
    };
    let mut kept = Work::default();
    let back = explaining(&repo, &first).await;
    crate::reasons::tests::came_back(&mut kept, RunId(1), back);
    let acts = acts(&repo, Fake::new(&main)).declared_by(listing());
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let answering = tokio::spawn(async move {
        while let Some(message) = said.recv().await {
            if let service::Message::HappenedAndKept { kept, .. } = message {
                // default: a stop that no longer waits has nothing to be told.
                let _ = kept.send(true);
            }
        }
    });
    let merge = async |round: Round| {
        let reply = RoundReply::new(round.work, RunId(5), to.clone());
        let mut stop = Stop::never().hosting(reply.hosting());
        acts.inner.act(&round, &reply.teller(), &mut stop).await
    };
    let later = merge(lot_round(WorkNumber(2), Work::default(), &second, &main));
    let earlier = async {
        let refused = merge(lot_round(WORK, kept.clone(), &first, &main)).await;
        let why = super::words().merge.unreviewed_reasons.clone();
        assert_eq!(refused.err(), Some(Failed::passing(why)));
        let landed = |asked: &Asked| matches!(asked, Asked::Land(_));
        assert!(
            !acts.inner.host.asked().iter().any(landed),
            "nothing of the lot is pushed"
        );
        let list = [(
            "expected_files".to_string(),
            "`data/a.txt`: The plan says two.".to_string(),
        )];
        merge(lot_round(WORK, reviewed_lists(kept.clone(), &list), &first, &main)).await
    };
    let (later, earlier) = tokio::join!(later, earlier);
    later.expect("the later work lands");
    earlier.expect("the earlier work lands");
    let pushes: Vec<_> = (acts.inner.host.asked().into_iter())
        .filter(|asked| matches!(asked, Asked::Land(_)))
        .collect();
    assert_eq!(
        pushes,
        [Asked::Land(vec![first.clone(), second.clone()])],
        "one push of both"
    );
    drop(to);
    drop(answering);
}

// A work of before the protected files had a list: the owner let its protected change merge, its expected values are
// listed and reviewed, and its check passed. Its merge reads the branch with nothing changed since, so it writes no
// first list of the protected files for the review to judge, and lands.
#[tokio::test]
async fn a_work_that_passed_before_the_protected_list_gets_none_at_a_head_that_is_not_new() {
    let (repo, _) = changing("data/a.txt").await;
    let head = commit(&repo.place(WORK).dir, "AGENTS.md", "two\n");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let unasked = listed_round("check", written(&[("code", "Says two.")]), &head);
    let (first, _, _) = act_on(&repo, &unasked).await;
    let Ok(Done::HandsIn(came)) = first else {
        panic!("the check does not ask: {:?}", first.err());
    };
    let question = came.engine.first().expect("the owner is asked").clone();
    let merges = crate::acts::asks().protected.merges;
    let mut kept = crate::protected::tests::asked_with(question, Some(merges));
    crate::reasons::tests::came_back(&mut kept, RunId(8), Arc::new(explaining(&repo, &head).await));
    let list = [(
        "expected_files".to_string(),
        "`data/a.txt`: The plan says two.".to_string(),
    )];
    let mut kept = reviewed_lists(kept, &list);
    passed_check(&mut kept, &head, &main);
    let (merged, told, _) = act_on(&repo, &listed_round("merge", kept, &head)).await;
    assert_eq!(told, [], "no list is written");
    merged.expect("the merge lands");
}

// A read an act makes next of a head nothing has read publishes the reasons with it, as a completion's does.
#[tokio::test]
async fn a_head_an_act_reads_next_comes_with_the_reasons_of_its_files() {
    let (repo, head) = changing("data/a.txt").await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let stale = run(&repo.place(WORK).dir, &["rev-parse", "HEAD~1"]);
    let mut kept = Work::default();
    crate::reasons::tests::came_back(&mut kept, RunId(3), Arc::new(explaining(&repo, &head).await));
    let round = listed_round("merge", kept, &stale);
    let acts = acts(&repo, Fake::new(&main)).declared_by(listing());
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let moved = acts
        .inner
        .tell_changed_head(&round, &repo.place(WORK), &main, &teller)
        .await;
    assert_eq!(moved, Ok(true));
    let mut written = written_from_outside(&mut told);
    written.sort();
    let listed = ("expected_files".to_string(), LISTED_EXPECTED.to_string());
    assert_eq!(written, [listed, ("head".to_string(), head)]);
}

/// A started work in conflict with main, checked by the act where the records say main's head only if `main_kept`, and
/// the work's head only if `head_kept`: the round is told both and asks for no verdict, and this is what the check came
/// to.
async fn met_a_conflict(main_kept: bool, head_kept: bool) -> Result<Done, Failed> {
    let repo = Repo::new("true");
    started(&repo).await;
    let place = repo.place(WORK);
    let before = run(&repo.project.repo, &["rev-parse", &place.reference()]);
    let old = run(&repo.project.repo, &["rev-parse", "main"]);
    let main = commit(&repo.project.repo, "farewell.txt", "Goodbye.\n");
    let head = commit(&place.dir, "weather.txt", "Sunny.\n");
    let flow = acts_flow_with_head();
    let said = |at: &str| {
        super::main_at(&flow, &repo.project.main)(at)
            .expect("the flow has main")
            .1
    };
    let mut round = round_of(acts_flow_with_head(), "check", if head_kept { &head } else { &before });
    let mut kept = (*round.kept).clone();
    write_outside(&mut kept, "main", &said(if main_kept { &main } else { &old }));
    // The round's beginning, which the commit the check makes is dated by.
    let at = kept.tick();
    kept.records.push_rounds(decide::Round { run: RunId(5), at });
    kept.moments.push(work::Moment {
        from: at,
        at: Time(1_765_000_000_000),
        launch: None,
        applied: None,
    });
    round.kept = Arc::new(kept);
    let acts = acts(&repo, Fake::new(&main));
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, RunId(5), to).teller();
    let done = acts.inner.act(&round, &teller, &mut Stop::never()).await;
    assert_eq!(acts.inner.host.asked(), [Asked::Main], "no verdict is asked for");
    let mut wrote = Vec::new();
    while let Ok(message) = told.try_recv() {
        if let service::Message::Happened {
            event:
                engine::Event::WroteForRound { block, content, .. } | engine::Event::AdoptedMain { block, content, .. },
            ..
        } = message
        {
            wrote.push((block.to_string(), content));
        }
    }
    assert!(wrote.contains(&("main".to_string(), said(&main))), "{wrote:?}");
    assert!(wrote.contains(&("head".to_string(), head.clone())), "{wrote:?}");
    done
}

/// The check failed in passing with the conflict's words.
fn left_to_the_look(done: Result<Done, Failed>) {
    let failed = done.err().expect("the check fails in passing");
    assert_eq!(failed.kind, Some(decide::run::Failure::Passing), "{failed:?}");
    assert!(failed.why.contains("farewell.txt"), "{failed:?}");
}

// A conflict on a head of main or of the work that the records do not say is no verdict on the work: the check tells both
// to its round and fails in passing, so that the look at whether the work merges sends it on, counted apart from the
// check's own failures.
#[tokio::test]
async fn a_conflict_on_a_head_of_the_work_the_records_do_not_say_is_left_to_the_look() {
    left_to_the_look(met_a_conflict(true, false).await);
}

#[tokio::test]
async fn a_conflict_on_a_head_of_main_the_records_do_not_say_is_left_to_the_look() {
    left_to_the_look(met_a_conflict(false, true).await);
}

// A conflict on the head of main and the head the records both say is one the look has had: the check fails with it, and
// it counts, so that a conflict that is not mended does not go round unseen.
#[tokio::test]
async fn a_conflict_on_heads_the_records_both_say_fails_the_check() {
    let Ok(Done::HandsIn(came)) = met_a_conflict(true, true).await else {
        panic!("the check does not hand in");
    };
    assert!(came.writes.iter().any(|w| w.content.contains("farewell.txt")));
}

/// Stops a check after its dispatch or after its verdict, before the round hands in.
async fn stopped_with_list(then: Option<&str>, after_verdict: bool, unconfirmed: Option<&str>) -> Vec<Vec<String>> {
    stop_check(then, after_verdict, unconfirmed, false).await
}

async fn stop_check(
    then: Option<&str>,
    after_verdict: bool,
    unconfirmed: Option<&str>,
    restarted: bool,
) -> Vec<Vec<String>> {
    let repo = Repo::new("true");
    started(&repo).await;
    let main = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let host = Fake::new(&main).noting_runs();
    let host = match unconfirmed {
        Some(why) => host.cancellation_unconfirmed(why),
        None => host,
    };
    let host = if after_verdict {
        host.judges(Ok(Some(Verdict::default())))
    } else {
        host.taking_whole(10_000)
    };
    let acts = acts(&repo, host);
    let mut kept = Work::default();
    write_outside(&mut kept, "lot", "Checked and merged together, in this order: W1.");
    let mut round = checking(item("Greet the user"), kept);
    let flow = Arc::new(acts_flow_with_lists());
    let check = (flow.cells.iter()).find(|cell| cell.act.as_deref() == Some("check"));
    round.cell = check.expect("the flow has a check").clone();
    round.flow = flow.clone();
    let mut later = round.clone();
    if let Some(then) = then {
        write_outside(Arc::make_mut(&mut later.kept), "lot", then);
    }
    let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
    acts.give(round, RoundReply::new(WORK, RunId(4), to.clone()));
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        if after_verdict {
            loop {
                let message = told.recv().await.expect("the check publishes its verdict");
                if matches!(
                    message,
                    service::Message::Happened {
                        event: engine::Event::LotChecked { .. },
                        ..
                    }
                ) {
                    return;
                }
            }
        }
        while !acts
            .inner
            .host
            .asked()
            .iter()
            .any(|asked| matches!(asked, Asked::Verdict(_)))
        {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the old check has asked for a workflow");
    let acts = if restarted {
        let call = acts
            .inner
            .host
            .asked()
            .into_iter()
            .find_map(|asked| match asked {
                Asked::Verdict(commit) => Some(commit),
                _ => None,
            })
            .expect("the old check dispatched a workflow");
        let kept = Arc::make_mut(&mut later.kept);
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run: later.run,
            round: later.number,
            operation: work::CheckCiOperation::Listed {
                workflow: "proof.yml".to_string(),
                call,
                ids: vec![1000],
                confirmed: None,
            },
        });
        Acts::new(
            acts.inner.host.clone(),
            repo.project.clone(),
            repo.data.clone(),
            TAG.to_string(),
            super::words(),
        )
        .declared_by(designed())
    } else {
        acts
    };
    acts.stop(later, RoundReply::new(WORK, RunId(4), to));
    let mut observations = Vec::new();
    loop {
        let message = told.recv().await.expect("the round ends");
        match message {
            service::Message::Happened {
                work,
                event: engine::Event::Returned { run, came, .. },
            } => {
                assert_eq!((work, run), (WORK, RunId(4)));
                assert!(came.writes.is_empty(), "a replaced check returns no verdict");
                break;
            }
            service::Message::WorkObservation { work, title, text, .. } => observations.push((work, title, text)),
            service::Message::Happened {
                event: engine::Event::Failed { why, .. },
                ..
            } => {
                panic!("the check failed: {why}");
            }
            _ => {}
        }
    }
    let cancelled = acts.inner.host.cancelled_ahead();
    if let Some(why) = unconfirmed {
        let [calls] = cancelled.as_slice() else {
            panic!("expected one cancellation request, got {cancelled:?}");
        };
        let [call] = calls.as_slice() else {
            panic!("expected one workflow call, got {calls:?}");
        };
        assert_eq!(
            observations,
            [(
                WORK,
                format!("Could not cancel all workflows for {WORK}"),
                format!("Merge check run 4, round 2.\nproof.yml ({call}): {why}"),
            )],
            "the observation arrives before the stopped round returns"
        );
    } else {
        assert!(observations.is_empty(), "{observations:?}");
    }
    cancelled
}

#[tokio::test]
async fn a_relisted_check_recovers_cleanup_when_the_carrier_restarts() {
    let cancelled = stop_check(
        Some("Checked and merged together, in this order: W1."),
        false,
        None,
        true,
    )
    .await;
    assert_eq!(cancelled.iter().flatten().count(), 1);
}

#[tokio::test]
async fn a_prefix_branch_survives_interruption_and_is_released_when_the_lot_changes() {
    use work::CheckCiOperation::{Dispatch, DispatchReceipt};

    let repo = Repo::new("true");
    let lot = "Checked and merged together, in this order: W1, W2, W3.";
    let mut kept = Work::default();
    write_outside(&mut kept, "lot", lot);
    let mut round = checking(item("Greet the user"), kept);
    round.flow = Arc::new(acts_flow_with_lists());
    round.cell = round
        .flow
        .cells
        .iter()
        .find(|cell| cell.act.as_deref() == Some("check"))
        .unwrap()
        .clone();
    let kept = Arc::make_mut(&mut round.kept);
    let prefix = work::PrefixCompletion {
        tail_work: 3,
        tail_run: RunId(8),
        works: vec![1, 2, 3],
    };
    for operation in [
        Dispatch {
            workflow: "ci.yml".into(),
            call: "early".into(),
            commit: Some("prefix".into()),
            discovery_ms: Some(100),
            runner: Some("github".into()),
            evidence: None,
            prefix_completion: Some(prefix),
        },
        DispatchReceipt {
            workflow: "ci.yml".into(),
            call: "early".into(),
            run: work::CheckCiRun {
                id: 42,
                repository: "o/r".into(),
            },
        },
    ] {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run: round.run,
            round: round.number,
            operation,
        });
    }
    for relisted in [false, true] {
        let mut stopped = round.clone();
        if relisted {
            write_outside(
                Arc::make_mut(&mut stopped.kept),
                "lot",
                "Checked and merged together, in this order: W1.",
            );
        }
        let acts = acts(&repo, Fake::new("main"));
        let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
        acts.stop(stopped, RoundReply::new(WORK, round.run, to));
        assert!(matches!(
            events.recv().await,
            Some(service::Message::Happened {
                event: engine::Event::Returned { .. },
                ..
            })
        ));
        if relisted {
            let branch = format!("wf-check/{}/run/8-0", git::branch_name(WorkNumber(3), TAG));
            assert_eq!(acts.inner.host.asked(), [Asked::DropPrefix(branch)]);
            assert_eq!(acts.inner.host.cancelled_ahead(), [vec!["early".to_string()]]);
        } else {
            assert!(acts.inner.host.asked().is_empty());
            assert!(acts.inner.host.cancelled_ahead().is_empty());
        }
    }
}

#[tokio::test]
async fn a_restarted_check_reports_an_unanswered_cancellation_before_returning() {
    use crate::host::github::Api;
    use crate::host::github::tests::{Hub, cancelled};
    use work::CheckCiOperation::{Cancel, Listed};

    let hub = Hub::new();
    let github = hub.github();
    let main = hub.main_on_github();
    let workflow = "ci.yml";
    let call = "stopped-check";
    let id = 1000;
    let attempt = 2;
    github.attempt_of(workflow, 0, Some(attempt));
    github.runs_go_on();
    github.hold_cancels();
    github
        .dispatch(
            workflow,
            "main",
            &[("commit".into(), main.clone()), ("call".into(), call.into())],
        )
        .await
        .expect("the original dispatch is accepted");
    github
        .cancel(id)
        .await
        .expect("GitHub answers the original cancellation");
    assert_eq!(github.going_on(&main), [id]);

    let list = "Checked and merged together, in this order: W1.";
    let mut kept = Work::default();
    write_outside(&mut kept, "lot", list);
    let mut round = checking(item("Greet the user"), kept);
    round.flow = Arc::new(acts_flow_with_lists());
    round.cell = round
        .flow
        .cells
        .iter()
        .find(|cell| cell.act.as_deref() == Some("check"))
        .expect("the flow has a check")
        .clone();
    let kept = Arc::make_mut(&mut round.kept);
    for operation in [
        Listed {
            workflow: workflow.into(),
            call: call.into(),
            ids: vec![id],
            confirmed: None,
        },
        Cancel {
            workflow: workflow.into(),
            call: call.into(),
            repository: github.repository().to_ascii_lowercase(),
            id,
            attempt,
        },
    ] {
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run: round.run,
            round: round.number,
            operation,
        });
    }
    write_outside(kept, "lot", list);

    let carrier = Acts::new(
        hub.host.clone(),
        hub.repo.project.clone(),
        hub.repo.data.clone(),
        TAG.into(),
        super::words(),
    );
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let run = round.run;
    carrier.stop(round, RoundReply::new(WORK, run, to));
    let (observation, returned) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        (
            messages.recv().await.expect("the observation"),
            messages.recv().await.expect("the stop reply"),
        )
    })
    .await
    .expect("cleanup reports the unanswered request and finishes");
    let service::Message::WorkObservation { work, title, text, .. } = observation else {
        panic!("the observation must arrive before the stop reply");
    };
    assert_eq!(work, WORK);
    assert_eq!(title, format!("Could not cancel all workflows for {WORK}"));
    assert_eq!(
        text,
        format!(
            "Merge check run {}, round 2.\n{workflow} ({call}, GitHub run {id}, attempt {attempt}): no reply to the cancellation request",
            run.0
        )
    );
    let service::Message::Happened {
        work,
        event: engine::Event::Returned { run: stopped, came, .. },
    } = returned
    else {
        panic!("expected the stop reply");
    };
    assert_eq!((work, stopped), (WORK, run));
    assert!(came.writes.is_empty());
    assert_eq!(cancelled(&hub), [id], "recovery does not send another cancellation");
    assert_eq!(github.going_on(&main), [id], "GitHub still shows the run active");
}

// A check told to stop for a list of its lot that names other works cancels the runs of the whole check it asked for;
// told to stop on the same list, as by an engine that stops, it cancels none. Fails where either is the other way.
#[tokio::test]
async fn a_check_stopped_for_another_list_cancels_the_runs_of_its_whole_check() {
    let relisted = stopped_with_list(Some("Checked and merged together, in this order: W2, W1."), false, None).await;
    assert_eq!(relisted.iter().flatten().count(), 1);
    let same = stopped_with_list(None, false, None).await;
    assert_eq!(same, Vec::<Vec<String>>::new());
}

#[tokio::test]
async fn a_relisted_check_cancels_its_runs_even_without_its_own_base_confirmation() {
    let cancelled = stopped_with_list(Some("Checked and merged together, in this order: W1."), false, None).await;
    assert_eq!(cancelled.iter().flatten().count(), 1);
}

#[tokio::test]
async fn a_relisted_check_cancels_its_runs_after_the_verdict_before_it_hands_in() {
    let cancelled = stopped_with_list(Some("Checked and merged together, in this order: W1."), true, None).await;
    assert_eq!(cancelled.iter().flatten().count(), 1);
}

#[tokio::test]
async fn a_relisted_check_reports_an_unconfirmed_cancellation_before_handing_in() {
    stopped_with_list(
        Some("Checked and merged together, in this order: W1."),
        true,
        Some("GitHub did not list the run, so cancellation could not be confirmed."),
    )
    .await;
}

/// Three works that write the same file, the last two merged and resolved by the mender. The landings do not change as
/// the batch is assembled again.
pub(crate) async fn three_works() -> (Repo, Round, String) {
    let (repo, mut round) = batch_of(&[
        (11, "shared", "first"),
        (12, "shared", "second"),
        (13, "shared", "third"),
    ])
    .await;
    let (parts, _) = assembled(&repo, &mut round).await;
    let dir = repo.place(WORK).dir;
    merge(&dir, &parts.left[0], "shared", "both");
    let fixed = merge(&dir, &parts.left[1], "shared", "all three");
    write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nResolved."));
    let (parts, _) = assembled(&repo, &mut round).await;
    assert_eq!(parts.steps.len(), 3);
    assert_eq!(run(&dir, &["show", "HEAD:shared"]), "all three");
    assert_eq!(assembled(&repo, &mut round).await.0.tip, parts.tip);
    (repo, round, parts.tip)
}

/// Merges the work as a mender does, with this file as the mender leaves it.
pub(crate) fn merge(dir: &std::path::Path, m: &driver::mq::Member, file: &str, text: &str) -> String {
    let subject = format!("Merge W{} (Item: {}): Change", m.work, m.item);
    merged(dir, &m.head, file, text, &subject)
}

fn merged(dir: &std::path::Path, head: &str, file: &str, text: &str, subject: &str) -> String {
    std::process::Command::new("git")
        .current_dir(dir)
        .args(["merge", "-q", "--no-commit", head])
        .output()
        .unwrap();
    std::fs::write(dir.join(file), text).unwrap();
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", subject]);
    run(dir, &["rev-parse", "HEAD"])
}

/// Commits a repair of these works.
pub(crate) fn repair(dir: &std::path::Path, file: &str, text: &str, works: &str) -> String {
    std::fs::write(dir.join(file), text).unwrap();
    run(dir, &["add", file]);
    run(
        dir,
        &["commit", "-q", "-m", &format!("Mend {file}\n\nTouches: {works}")],
    );
    run(dir, &["rev-parse", "HEAD"])
}

/// Gathers once and keeps what it writes: the assembly and its report.
pub(crate) async fn assembled(repo: &Repo, round: &mut Round) -> (driver::mq::Parts, String) {
    let (done, _, _) = act_on(repo, round).await;
    let Done::HandsIn(came) = done.unwrap() else {
        panic!("no assembly")
    };
    let kept = Arc::make_mut(&mut round.kept);
    for w in &came.writes {
        write_outside(kept, w.block.as_str(), &w.content);
    }
    (
        driver::mq::parts(&round.flow, kept).unwrap().unwrap(),
        came.writes[1].content.clone(),
    )
}

/// Works in the queue of a batch root that is to gather them: the number of each, a file and what it writes there.
pub(crate) async fn batch_of(works: &[(u64, &str, &str)]) -> (Repo, Round) {
    let repo = Repo::new("true");
    let round = batch_in(&repo, works).await;
    (repo, round)
}

async fn batch_in(repo: &Repo, works: &[(u64, &str, &str)]) -> Round {
    use driver::mq::{self, Admission, Member};
    let (numbers, places, base) = super::lots::started(repo, works).await;
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../flow/batch");
    let names = |ns: &[&str]| ns.iter().map(|s| s.to_string()).collect();
    let flow = flow::compile(
        &flow::read(&dir).unwrap(),
        &flow::Has {
            sources: names(&[
                "running",
                "main",
                "queue",
                "withdrawn",
                "reservation",
                "departures",
                "whole",
                "merge_mode",
                "answer",
                "conversation",
            ]),
            acts: names(&["gather", "whole", "land"]),
            tools: names(&["item_text", "query", "version", "run_tests", "conversation"]),
            ..Default::default()
        },
    )
    .unwrap();
    let mut round = round_of(flow, "gather", &base);
    let mut queue = vec![];
    for (w, place) in numbers.iter().zip(places) {
        let m = Member {
            work: w.0,
            item: w.0 + 100,
            head: run(&place.dir, &["rev-parse", "HEAD"]),
            entry: "entry".into(),
        };
        let a = Admission {
            member: m.clone(),
            name: format!("Change {}", w.0),
        };
        let mut kept = Work::default();
        write_outside(&mut kept, "entry", &mq::encode(&a));
        round.ahead.insert(*w, (ItemNumber(m.item), Arc::new(kept)));
        queue.push(m);
    }
    let kept = Arc::make_mut(&mut round.kept);
    let at = kept.tick();
    kept.records.extend_rounds([decide::Round { run: round.run, at }]);
    kept.moments = vec![work::Moment {
        from: at,
        at: Time(1_765_000_000_000),
        launch: None,
        applied: None,
    }]
    .into();
    write_outside(kept, "queue", &mq::encode(&queue));
    round
}

fn batch_cell(round: &mut Round, act: &str) {
    round.cell = round
        .flow
        .cells
        .iter()
        .find(|c| c.act.as_deref() == Some(act))
        .unwrap()
        .clone();
}

#[tokio::test]
async fn batch_lands_each_work_once_with_the_resolutions_of_the_mender() {
    use driver::mq;
    let (repo, mut round, tip) = three_works().await;
    let acts = Acts::new(
        Arc::new(repo.local()),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
    .declared_by(designed());
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, round.run, to).teller();
    let mut actions = vec![];
    let run_batch = async move {
        for act in ["whole", "land"] {
            batch_cell(&mut round, act);
            let result = acts.inner.act(&round, &teller, &mut Stop::never()).await.unwrap();
            let Done::HandsIn(came) = result else {
                panic!("no result for {act}")
            };
            if act == "whole" {
                assert_eq!(came.writes[0].value.as_deref(), Some("review"));
                for w in &came.writes {
                    write_outside(Arc::make_mut(&mut round.kept), w.block.as_str(), &w.content);
                }
            } else {
                assert_eq!(came.writes[0].content.matches("on main at").count(), 3);
            }
        }
    };
    let respond = async {
        while let Some(message) = messages.recv().await {
            if let service::Message::BatchLanding {
                tip: requested,
                action,
                kept,
                ..
            } = message
            {
                assert_eq!(requested, tip);
                actions.push(action);
                kept.send(true).unwrap();
            }
        }
    };
    tokio::join!(run_batch, respond);
    assert_eq!(actions, [mq::Landing::Reserve, mq::Landing::Landed]);
    assert_eq!(run(&repo.project.repo, &["rev-parse", "main"]), tip);
}

fn four_works() -> [(u64, &'static str, &'static str); 4] {
    [(11, "a", "11"), (12, "a", "12"), (13, "b", "13"), (14, "b", "14")]
}

fn works(steps: &[driver::mq::Step]) -> Vec<u64> {
    steps.iter().map(|s| s.member.work).collect()
}

/// The works the mender merged, with a repair of its own after them.
async fn mended() -> (Repo, Round) {
    let (repo, mut round) = batch_of(&four_works()).await;
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!(
        works(&parts.steps),
        [11, 13],
        "one that does not merge holds up no other"
    );
    assert_eq!(parts.left.iter().map(|m| m.work).collect::<Vec<_>>(), [12, 14]);
    for left in &parts.left {
        assert!(report.contains(&format!("W{} at {}", left.work, left.head)), "{report}");
    }
    assert!(report.contains(&format!("Tip {}.", parts.tip)), "{report}");
    let dir = repo.place(WORK).dir;
    merge(&dir, &parts.left[0], "a", "11 and 12");
    merge(&dir, &parts.left[1], "b", "13 and 14");
    let fixed = repair(&dir, "extra", "repair", "W11");
    write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nJoined."));
    (repo, round)
}

#[tokio::test]
async fn batch_gather_asks_for_every_conflict_at_once_and_takes_the_branch_as_the_mender_left_it() {
    let (repo, mut round) = mended().await;
    let dir = repo.place(WORK).dir;
    let handed_in = run(&dir, &["rev-parse", "HEAD"]);
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!(works(&parts.steps), [11, 13, 12, 14]);
    assert_eq!(parts.failures, 0, "a conflict is no failed check");
    assert_eq!((&parts.tip, &parts.later[0].commit), (&handed_in, &handed_in));
    assert!(!report.contains("Joined."), "{report}");
    let log = run(&dir, &["log", "--first-parent", "--format=%s", "-5"]);
    let merges = "Merge W14 (Item: 114): Change\nMerge W12 (Item: 112): Change\nMerge W13 (Item: 113): Change 13\n\
                  Merge W11 (Item: 111): Change 11";
    assert_eq!(log, format!("Mend extra\n{merges}"));
    for step in &parts.steps {
        assert_eq!(
            run(&dir, &["rev-parse", &format!("{}^2", step.commit)]),
            step.member.head
        );
    }
    let shown = |of: &driver::mq::Step| run(&dir, &["show", "--format=", "--remerge-diff", &of.commit]);
    assert_eq!(shown(&parts.steps[1]), "", "a clean merge is as Git makes it");
    assert!(shown(&parts.steps[2]).contains("11 and 12"));
}

#[tokio::test]
async fn batch_merges_a_main_that_moved_and_leaves_the_branch_as_it_is() {
    let (repo, mut round) = mended().await;
    let before = assembled(&repo, &mut round).await.0;
    let main = &repo.project.repo;
    let dir = repo.place(WORK).dir;
    let shown = |file: &str| run(&dir, &["show", &format!("HEAD:{file}")]);
    let moved = commit(main, "beside", "more");
    let (parts, _) = assembled(&repo, &mut round).await;
    assert_eq!((&parts.steps, &parts.main), (&before.steps, &moved));
    assert_eq!(run(&dir, &["rev-parse", "HEAD^1"]), before.tip);
    assert_eq!(run(&dir, &["rev-parse", "HEAD^2"]), moved);
    assert_eq!(
        run(&dir, &["log", "-1", "--format=%s"]),
        format!("Merge main at {moved}")
    );
    assert_eq!(
        [shown("a"), shown("extra"), shown("beside")],
        ["11 and 12", "repair", "more"]
    );
    // One that conflicts is the mender's to merge.
    let moved = commit(main, "a", "main");
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!(parts.takes.as_ref(), Some(&moved));
    assert!(
        report.contains(&format!("Main moved and conflicts. Merge its commit {moved}.")),
        "{report}"
    );
    let fixed = merged(&dir, &moved, "a", "all", &format!("Merge main at {moved}"));
    write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nAgain."));
    let (parts, _) = assembled(&repo, &mut round).await;
    assert_eq!((&parts.steps, &parts.main, &parts.tip), (&before.steps, &moved, &fixed));
    assert!(parts.takes.is_none() && parts.unjudged());
}

#[tokio::test]
async fn batch_gather_makes_again_only_what_a_withdrawn_work_touched() {
    let (repo, mut round) = mended().await;
    assembled(&repo, &mut round).await;
    let removed = driver::mq::Withdrawn {
        number: 1,
        reasons: [(13, "Stopped".into())].into(),
    };
    write_outside(
        Arc::make_mut(&mut round.kept),
        "withdrawn",
        &driver::mq::encode(&removed),
    );
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!(works(&parts.steps), [11, 14, 12]);
    assert!(parts.lost.is_empty(), "the repair touches another work: {report}");
    let heads = |parts: &driver::mq::Parts| parts.resolved.iter().map(|r| r.head.clone()).collect::<Vec<_>>();
    assert_eq!(
        heads(&parts),
        [parts.steps[2].member.head.clone()],
        "one that merges cleanly now is no resolution"
    );
    let dir = repo.place(WORK).dir;
    assert_eq!(run(&dir, &["show", "HEAD:a"]), "11 and 12");
    assert_eq!(run(&dir, &["show", "HEAD:b"]), "14");
    // The next to go is the one the repair touches.
    let removed = driver::mq::Withdrawn {
        number: 1,
        reasons: [(13, "Stopped".into()), (11, "Stopped".into())].into(),
    };
    write_outside(
        Arc::make_mut(&mut round.kept),
        "withdrawn",
        &driver::mq::encode(&removed),
    );
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!((parts.lost.len(), parts.later.len()), (1, 0));
    assert!(heads(&parts).is_empty() && !parts.unjudged());
    assert!(report.contains(&format!(
        "no longer apply. Make again what is still needed.\n{}",
        parts.lost[0]
    )));
    // The mender may find that nothing of it is needed.
    write_outside(
        Arc::make_mut(&mut round.kept),
        "mend",
        &format!("{}\nNot needed.", parts.tip),
    );
    assert!(assembled(&repo, &mut round).await.0.lost.is_empty());
}

fn withdraw(round: &mut Round, works: &[u64]) {
    let removed = driver::mq::Withdrawn {
        number: 1,
        reasons: works.iter().map(|w| (*w, "Stopped".to_string())).collect(),
    };
    let kept = Arc::make_mut(&mut round.kept);
    write_outside(kept, "withdrawn", &driver::mq::encode(&removed));
}

#[tokio::test]
async fn batch_whose_works_all_left_asks_the_mender_for_nothing() {
    let (repo, mut round) = mended().await;
    withdraw(&mut round, &[11, 12, 13, 14]);
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!(report, "No works remain.");
    assert!(!parts.unfinished() && parts.steps.is_empty() && parts.pending.is_empty());
}

// The mender hands in the merge it made and asks about the next. The branch keeps the merge, and the check waits until
// the mender has acted on the answer, though the work asked about left.
#[tokio::test]
async fn batch_gather_takes_commits_beside_an_open_question_and_holds_the_check() {
    let (repo, mut round) = batch_of(&four_works()).await;
    let (parts, _) = assembled(&repo, &mut round).await;
    let dir = repo.place(WORK).dir;
    let first = merge(&dir, &parts.left[0], "a", "11 and 12");
    let cell = (round.flow.cells.iter().zip(round.flow.flow.cells()))
        .find(|(_, c)| c.outputs.contains(&"mend".into()))
        .map(|(cell, _)| cell.id.clone())
        .unwrap();
    let kept = Arc::make_mut(&mut round.kept);
    write_outside(kept, "mend", &format!("{first}\ndone"));
    let asked = kept.tick();
    kept.records.push_questions(decide::Questioned {
        name: "way".into(),
        cell,
        run: round.run,
        engine: false,
        waits: true,
        withdrawn: false,
        at: asked,
    });
    let (parts, report) = assembled(&repo, &mut round).await;
    assert_eq!((works(&parts.steps), &parts.tip), (vec![11, 13, 12], &first));
    assert_eq!((parts.left[0].work, parts.asked), (14, true));
    assert!(report.contains("The check waits"), "{report}");
    let kept = Arc::make_mut(&mut round.kept);
    let at = kept.tick();
    kept.records.push_answers(decide::Answered {
        question: "way".into(),
        version: asked,
        option: 1,
        why: None,
        at,
    });
    withdraw(&mut round, &[14]);
    let (parts, _) = assembled(&repo, &mut round).await;
    assert_eq!(works(&parts.steps), [11, 13, 12]);
    assert!(
        parts.left.is_empty() && parts.unfinished(),
        "the answer is not acted on"
    );
    write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{}\ndone", parts.tip));
    assert!(!assembled(&repo, &mut round).await.0.unfinished());
}

// The answer can come before Gather reads what stood beside the question.
#[tokio::test]
async fn batch_gather_holds_the_check_for_an_answer_the_mender_was_not_given() {
    let (repo, mut round) = batch_of(&[(11, "a", "x")]).await;
    let (parts, _) = assembled(&repo, &mut round).await;
    assert!(!parts.unfinished());
    let mender = (round.flow.cells.iter().zip(round.flow.flow.cells()))
        .find(|(_, c)| c.outputs.contains(&"mend".into()))
        .map(|(cell, _)| cell.id.clone())
        .unwrap();
    let questions = engine::asked::questions_of(&round.flow, &mender).unwrap().clone();
    let runs = |kept: &mut Work, run, told: Option<decide::Seq>| {
        let at = kept.tick();
        kept.records.push_started(decide::Started {
            run,
            cell: mender.clone(),
            at,
            because: Vec::new(),
            basis: [(questions.clone(), told)].into(),
        });
        let at = kept.tick();
        kept.records.push_finished(decide::Finished {
            run,
            at,
            writes: Vec::new(),
            dealt_with: None,
            waits_for: None,
            waits_for_questions: None,
        });
        write_outside(kept, "mend", &format!("{}\ndone", parts.tip));
    };
    let kept = Arc::make_mut(&mut round.kept);
    runs(kept, RunId(70), None);
    let asked = kept.tick();
    kept.records.push_questions(decide::Questioned {
        name: "way".into(),
        cell: mender.clone(),
        run: RunId(70),
        engine: false,
        waits: true,
        withdrawn: false,
        at: asked,
    });
    let at = kept.tick();
    kept.records.push_answers(decide::Answered {
        question: "way".into(),
        version: asked,
        option: 1,
        why: None,
        at,
    });
    assert!(assembled(&repo, &mut round).await.0.asked);
    runs(Arc::make_mut(&mut round.kept), RunId(71), Some(at));
    assert!(!assembled(&repo, &mut round).await.0.asked);
}

#[tokio::test]
async fn a_batch_of_many_works_and_files_gives_the_agents_little() {
    let files: Vec<_> = (0..2).map(|n| format!("file-{n}")).collect();
    let many: Vec<_> = (0..4u64)
        .map(|n| (n + 11, files[n as usize / 2].as_str(), "x"))
        .collect();
    let (repo, mut round) = batch_of(&many).await;
    let dir = repo.place(WorkNumber(11)).dir;
    for n in 0..200 {
        std::fs::write(dir.join(format!("more-{n}")), "x").unwrap();
    }
    run(&dir, &["add", "."]);
    run(&dir, &["commit", "-q", "-m", "Many files"]);
    let head = run(&dir, &["rev-parse", "HEAD"]);
    let mut queue: Vec<driver::mq::Member> =
        serde_json::from_str(&driver::mq::text(&round.kept, &"queue".into()).unwrap()).unwrap();
    queue[0].head = head;
    let admitted = driver::mq::Admission {
        member: queue[0].clone(),
        name: "Change 11".into(),
    };
    let entry = &mut round.ahead.get_mut(&WorkNumber(11)).unwrap().1;
    write_outside(Arc::make_mut(entry), "entry", &driver::mq::encode(&admitted));
    write_outside(Arc::make_mut(&mut round.kept), "queue", &driver::mq::encode(&queue));
    let (_, report) = assembled(&repo, &mut round).await;
    let kept = &round.kept;
    let works = driver::mq::text(kept, &"works".into()).unwrap();
    // The head of a work and its title are all that grow with the batch.
    assert!(works.len() + report.len() < 4 * 200, "{}", works.len() + report.len());
}

#[tokio::test]
async fn only_a_mend_after_a_failed_check_counts_toward_the_four() {
    let (repo, mut round, _) = three_works().await;
    let dir = repo.place(WORK).dir;
    for failures in [1, 2] {
        write_valued(Arc::make_mut(&mut round.kept), "whole", "Red.", "no");
        let fixed = repair(&dir, "extra", &failures.to_string(), "main");
        write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nFix."));
        assert_eq!(assembled(&repo, &mut round).await.0.failures, failures);
    }
}

#[tokio::test]
async fn batch_joins_the_lines_two_works_add_to_a_protected_file() {
    let repo = Repo::new("true");
    commit(&repo.project.repo, "AGENTS.md", "one\n");
    let mut round = batch_in(
        &repo,
        &[(11, "AGENTS.md", "one\ntwo\n"), (12, "AGENTS.md", "one\nthree\n")],
    )
    .await;
    let (parts, _) = assembled(&repo, &mut round).await;
    let dir = repo.place(WORK).dir;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let start = round.clone();
    for (text, choice) in [
        ("one\ntwo\nthree\n", "review"),
        ("one\ntwo\nthree\nfour\n", "no"),
        ("two\nthree\n", "no"),
    ] {
        round = start.clone();
        run(&dir, &["reset", "-q", "--hard", &parts.tip]);
        let fixed = merge(&dir, &parts.left[0], "AGENTS.md", text);
        write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nJoined."));
        assembled(&repo, &mut round).await;
        batch_cell(&mut round, "whole");
        let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default())))).declared_by(listing());
        let report = batch_choice(&round, &acts, choice).await;
        assert_eq!(report.contains("AGENTS.md"), choice == "no", "{report}");
    }
    // A repair may join the two sides anew, and add nothing else.
    for (text, choice) in [("one\nthree\ntwo\n", "review"), ("one\nthree\ntwo\nfour\n", "no")] {
        round = start.clone();
        run(&dir, &["reset", "-q", "--hard", &parts.tip]);
        merge(&dir, &parts.left[0], "AGENTS.md", "one\ntwo\nthree\n");
        let fixed = repair(&dir, "AGENTS.md", text, "W11");
        write_outside(Arc::make_mut(&mut round.kept), "mend", &format!("{fixed}\nJoined."));
        assembled(&repo, &mut round).await;
        batch_cell(&mut round, "whole");
        let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default())))).declared_by(listing());
        batch_choice(&round, &acts, choice).await;
    }
}

// A point left standing as an earlier batch closed is not of this one.
#[tokio::test]
async fn batch_whole_counts_only_a_review_of_its_own_batch() {
    let (repo, mut round) = batch_of(&[(11, "file-11", "x")]).await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    write_valued(Arc::make_mut(&mut round.kept), "mend_ok", "", "no");
    write_valued(Arc::make_mut(&mut round.kept), "closed", "Batch 1 closed.", "done");
    assembled(&repo, &mut round).await;
    batch_cell(&mut round, "whole");
    let acts = || acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default()))));
    batch_choice(&round, &acts(), "yes").await;
    write_valued(Arc::make_mut(&mut round.kept), "mend_ok", "", "no");
    batch_choice(&round, &acts(), "review").await;
}

async fn batch_choice(round: &Round, acts: &Acts<Fake>, expected: &str) -> String {
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, round.run, to).teller();
    let done = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        acts.inner.act(round, &teller, &mut Stop::never()),
    )
    .await
    .expect("no reservation");
    if matches!(expected, "incomplete" | "fault") {
        assert!(done.is_err());
    } else if let Done::HandsIn(came) = done.unwrap()
        && let Some(w) = came.writes.first()
    {
        assert_eq!(w.block.as_str(), "whole");
        assert_eq!(w.value.as_deref(), Some(expected));
        return came
            .writes
            .iter()
            .map(|w| w.content.as_str())
            .collect::<Vec<_>>()
            .join("\n");
    }
    while let Ok(message) = messages.try_recv() {
        if let service::Message::Happened {
            event:
                engine::Event::Wrote {
                    block, content, value, ..
                }
                | engine::Event::WroteForRound {
                    block, content, value, ..
                },
            ..
        } = message
        {
            assert_eq!(block.as_str(), "whole");
            assert_eq!(value.as_deref(), Some(expected));
            return content;
        }
    }
    panic!("no check result")
}

#[tokio::test]
async fn batch_whole_distinguishes_a_missing_verdict_a_fault_and_a_red_main() {
    let (repo, mut round, tip) = three_works().await;
    batch_cell(&mut round, "whole");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    for (verdict, choice) in [
        (Ok(None), "incomplete"),
        (Err(Failed::passing("Host unavailable.")), "fault"),
        (
            Ok(Some(Verdict {
                held: Some("Fails on main.".into()),
                ..Default::default()
            })),
            "no",
        ),
        (Ok(Some(Verdict::default())), "review"),
    ] {
        let acts = acts(&repo, Fake::new(&main).judges(verdict));
        assert!(batch_choice(&round, &acts, choice).await.contains(&tip));
        assert_eq!(acts.inner.host.whole_verdicts(), 1);
    }
}

#[tokio::test]
async fn batch_whole_refuses_protected_temporary_and_expected_resolutions() {
    let (repo, mut round, _) = three_works().await;
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    for (protected, temporary, expected) in [(true, false, false), (true, true, false), (false, false, true)] {
        let paths = |on: bool| on.then(|| "shared".to_string()).into_iter().collect();
        let judged = Fake::new(&main).judges(Ok(Some(Verdict::default())));
        let acts = acts(&repo, judged).declared_by(service::Swap::new(super::Protecting {
            tree: "design/".into(),
            paths: paths(protected),
            temporary: paths(temporary),
            expected: paths(expected),
            ..Default::default()
        }));
        batch_cell(&mut round, "whole");
        let report = batch_choice(&round, &acts, "no").await;
        assert!(
            report.contains("- the guarded files") && report.contains("shared"),
            "{report}"
        );
        assert_eq!(acts.inner.host.whole_verdicts(), 1);
    }
}

#[tokio::test]
async fn batch_whole_checks_the_forms_and_duplicate_names_on_the_assembled_commit() {
    use driver::mq;
    let (repo, mut round, _) = three_works().await;
    batch_cell(&mut round, "whole");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let dir = repo.place(WORK).dir;
    std::fs::create_dir_all(dir.join("design/decisions")).unwrap();
    let first = commit(&dir, "design/decisions/a.md", &super::tests::formed("A", "keep-it"));
    let mut parts = mq::parts(&round.flow, &round.kept).unwrap().unwrap();
    for (text, fault) in [
        (
            "# B\n\nCovers B.\n\n### decision other\nIt holds.\n".to_string(),
            "a decision has",
        ),
        (super::tests::formed("B", "keep-it"), "the name is taken"),
    ] {
        run(&dir, &["reset", "--hard", &first]);
        parts.tip = commit(&dir, "design/decisions/b.md", &text);
        write_outside(Arc::make_mut(&mut round.kept), "parts", &mq::encode(&parts));
        // The checked commit is still named even if the disposable branch has moved.
        run(&dir, &["reset", "--hard", &main]);
        let red = Verdict {
            failed: Some("A test failed.".into()),
            ..Default::default()
        };
        let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(red))));
        let report = batch_choice(&round, &acts, "no").await;
        assert!(report.contains(fault) && report.contains("A test failed."), "{report}");
    }
}

#[tokio::test]
async fn batch_whole_accepts_a_combined_mend_once_the_expected_file_is_restored() {
    use driver::mq;
    let (repo, mut round, _) = three_works().await;
    batch_cell(&mut round, "whole");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let dir = repo.place(WORK).dir;
    std::fs::create_dir_all(dir.join("data")).unwrap();
    let mut parts = mq::parts(&round.flow, &round.kept).unwrap().unwrap();
    for restored in [false, true] {
        let after = if restored {
            run(&dir, &["rm", "data/result"]);
            commit(&dir, "code", "fixed")
        } else {
            commit(&dir, "data/result", "changed")
        };
        parts.later.push(mq::Later {
            commit: after.clone(),
            main: None,
        });
        parts.tip = after;
        write_outside(Arc::make_mut(&mut round.kept), "parts", &mq::encode(&parts));
        let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(Verdict::default())))).declared_by(listing());
        let report = batch_choice(&round, &acts, if restored { "review" } else { "no" }).await;
        if !restored {
            assert!(report.contains("data/result"), "{report}");
        }
    }
}

#[tokio::test]
async fn batch_whole_names_a_bounded_list_of_failures_and_keeps_the_output_apart() {
    let (repo, mut round) = batch_of(&[(11, "file-11", "x")]).await;
    assembled(&repo, &mut round).await;
    batch_cell(&mut round, "whole");
    let main = run(&repo.project.repo, &["rev-parse", "main"]);
    let red = Verdict {
        failed: Some("A very long output.".into()),
        names: (0..200).map(|n| format!("test-{n}")).collect(),
        ..Default::default()
    };
    let acts = acts(&repo, Fake::new(&main).judges(Ok(Some(red))));
    let (to, _messages) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, round.run, to).teller();
    let Done::HandsIn(came) = acts.inner.act(&round, &teller, &mut Stop::never()).await.unwrap() else {
        panic!("no check result")
    };
    let said = &came.writes[0].content;
    assert!(
        said.contains("200 failed.") && said.contains("- test-39\nand 160 more"),
        "{said}"
    );
    assert!(
        !said.contains("A very long output.") && said.contains("whole_output"),
        "{said}"
    );
    assert_eq!(came.writes[2].block.as_str(), "whole_output");
    assert_eq!(came.writes[2].content, "A very long output.");
}

#[tokio::test]
async fn batch_whole_recovers_the_dispatch_and_receipt_before_listing() {
    let (repo, mut round, _) = three_works().await;
    // Main moved by another hand while the batch was open.
    let main = &repo.project.repo;
    let began = run(main, &["rev-parse", "main"]);
    commit(main, "beside", "more");
    let other = ["-c", "user.name=Another", "-c", "user.email=another@example.com"];
    run(
        main,
        &[&other[..], &["commit", "--amend", "--no-edit", "--reset-author"]].concat(),
    );
    let (parts, report) = assembled(&repo, &mut round).await;
    assert!(
        report.contains(&format!("Base {began}.")) && parts.main != began,
        "{report}"
    );
    batch_cell(&mut round, "whole");
    let judged = acts(&repo, Fake::new(&parts.main).judges(Ok(Some(Verdict::default()))));
    batch_choice(&round, &judged, "review").await;
    let base = run(&repo.project.repo, &["rev-parse", "main"]);
    for attempt in 1..=2 {
        let mut host = Fake::new(&base).judges(Ok(Some(Verdict::default())));
        host.recover_dispatch = true;
        let acts = acts(&repo, host);
        round.number = attempt;
        let (to, mut told) = tokio::sync::mpsc::unbounded_channel();
        acts.give(round.clone(), RoundReply::new(WORK, round.run, to));
        loop {
            match tokio::time::timeout(std::time::Duration::from_secs(10), told.recv())
                .await
                .unwrap()
                .expect("the round ends")
            {
                service::Message::HappenedAndKept {
                    event:
                        engine::Event::CheckCi {
                            run,
                            round: which,
                            operation,
                        },
                    kept,
                    ..
                } => {
                    let work = Arc::make_mut(&mut round.kept);
                    let at = work.tick();
                    work.keep_check_ci(work::CheckCi {
                        at,
                        run,
                        round: which,
                        operation,
                    });
                    kept.send(true).unwrap();
                }
                service::Message::Happened {
                    event: engine::Event::Returned { .. },
                    ..
                } => break,
                service::Message::Happened {
                    event: engine::Event::Failed { why, .. },
                    ..
                } => panic!("{why}"),
                _ => {}
            }
        }
        assert_eq!(round.kept.check_ci.len(), 2);
    }
}

/// Start a fresh carrier. Keep only the reservation changes it asks the store for.
async fn landing_attempt(
    repo: &Repo,
    host: Arc<Fake>,
    round: &mut Round,
) -> (Result<Done, Failed>, Vec<driver::mq::Landing>) {
    use driver::mq::Landing;
    let acts = Acts::new(
        host.clone(),
        repo.project.clone(),
        repo.data.clone(),
        TAG.to_string(),
        super::words(),
    )
    .declared_by(designed());
    let (to, mut messages) = tokio::sync::mpsc::unbounded_channel();
    let teller = RoundReply::new(WORK, round.run, to).teller();
    let saved = round.clone();
    let run = async move { acts.inner.act(&saved, &teller, &mut Stop::never()).await };
    let respond = async {
        let mut actions = vec![];
        while let Some(message) = messages.recv().await {
            if let service::Message::BatchLanding { tip, action, kept, .. } = message {
                let work = Arc::make_mut(&mut round.kept);
                let at = work.tick();
                work.records.push_written(Written {
                    block: "reservation".into(),
                    by: Outsider::Outside,
                    matters: false,
                    value: Some(
                        match action {
                            Landing::Reserve => "reserved",
                            Landing::Landed => "landed",
                            Landing::Released => "released",
                        }
                        .into(),
                    ),
                    said_to: None,
                    exchange: None,
                    empty: false,
                    at,
                });
                work.contents.insert(("reservation".into(), at), tip.into());
                actions.push(action);
                kept.send(true).unwrap();
            }
        }
        actions
    };
    tokio::join!(run, respond)
}

#[tokio::test]
async fn batch_closes_with_a_failed_promotion_and_the_next_one_tries_again() {
    use driver::mq::{self, Landing};
    let (repo, mut round, tip) = three_works().await;
    batch_cell(&mut round, "land");
    write_outside(Arc::make_mut(&mut round.kept), "publication", "hosted runs");
    let host = Arc::new(Fake::new(&run(&repo.project.repo, &["rev-parse", "main"])));
    let (result, actions) = landing_attempt(&repo, host.clone(), &mut round).await;
    assert_eq!(actions, [Landing::Reserve, Landing::Landed]);
    let Done::HandsIn(came) = result.unwrap() else {
        panic!("no close")
    };
    let closed = &came.writes[0];
    assert_eq!(closed.value.as_deref(), Some("unpromoted"));
    assert!(closed.content.contains("Promotion failed."), "{}", closed.content);
    write_valued(Arc::make_mut(&mut round.kept), "closed", &closed.content, "unpromoted");
    write_outside(
        Arc::make_mut(&mut round.kept),
        "queue",
        &mq::encode(&Vec::<mq::Member>::new()),
    );
    batch_cell(&mut round, "gather");
    landing_attempt(&repo, host.clone(), &mut round).await.0.unwrap();
    let promoted = host.asked().into_iter().filter(|a| *a == Asked::Promoted(tip.clone()));
    assert_eq!(promoted.count(), 2);
}

#[tokio::test]
async fn batch_restarts_after_a_lost_push_reply_and_main_advances() {
    use driver::mq::{self, Landing};
    let (repo, mut round, tip) = three_works().await;
    batch_cell(&mut round, "land");
    write_outside(Arc::make_mut(&mut round.kept), "publication", "hosted runs");
    let p = mq::parts(&round.flow, &round.kept).unwrap().unwrap();
    let base = run(&repo.project.repo, &["rev-parse", "main"]);
    let mut fake = Fake::new(&base);
    fake.lose_push_reply = true;
    let host = Arc::new(fake);
    let (result, actions) = landing_attempt(&repo, host.clone(), &mut round).await;
    assert_eq!(result.err().unwrap().why, "Lost the push reply.");
    assert_eq!(actions, [Landing::Reserve]);
    assert_eq!(host.main().await.unwrap(), tip);
    run(&repo.project.repo, &["reset", "--hard", &tip]);
    let advanced = commit(&repo.project.repo, "later", "by hand");
    // A fetched head whose history cannot be read says nothing about this push.
    host.moves("ffffffffffffffffffffffffffffffffffffffff");
    round.number += 1;
    let (result, actions) = landing_attempt(&repo, host.clone(), &mut round).await;
    assert!(result.err().unwrap().why.contains("Cannot read ancestry"));
    assert!(actions.is_empty());
    assert_eq!(mq::reservation(&round.flow, &round.kept).as_deref(), Some("reserved"));
    host.moves(&advanced);
    round.number += 1;
    let (result, actions) = landing_attempt(&repo, host.clone(), &mut round).await;
    assert_eq!(actions, [Landing::Landed]);
    let Done::HandsIn(came) = result.unwrap() else {
        panic!("no close")
    };
    assert!(came.writes[0].content.contains(&advanced));
    assert_eq!(came.writes[0].content.matches("on main at").count(), 3);
    let requests: Vec<_> = host
        .asked()
        .into_iter()
        .filter(|a| matches!(a, Asked::Published(..) | Asked::Land(..) | Asked::Promoted(..)))
        .collect();
    assert_eq!(
        requests,
        [Asked::Published(tip, "hosted runs".into()), Asked::Land(vec![p.tip]),]
    );
}

#[tokio::test]
async fn removing_direct_builds_leaves_the_repository_free() {
    let repo = Repo::new("true");
    started(&repo).await;
    let mut host = Fake::new(&run(&repo.project.repo, &["rev-parse", "main"]));
    let repository = Arc::new(tokio::sync::Mutex::new(()));
    let lock = repository.clone();
    let checked = Arc::new(std::sync::OnceLock::new());
    let called = checked.clone();
    host.removing = Some(Box::new(move || {
        let _held = lock.try_lock().expect("the repository is free while ssh waits");
        called.set(()).unwrap();
    }));
    let mut acts = acts(&repo, host);
    Arc::get_mut(&mut acts.inner).unwrap().repository = repository;
    acts.inner.release(&release(End::Cancelled)).await.unwrap();
    assert!(checked.get().is_some());
}
