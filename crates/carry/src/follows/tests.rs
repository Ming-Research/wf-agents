//! The directory of a work that follows main, in a repository made for each test: made by `place` at main's head on
//! no branch, and moved to the head of main a run is to see before the run, as the work's records keep that head,
//! taken through the engine's own loop (`engine::handle`).

use decide::{BlockId, Outsider};
use engine::{Came, Effect, Event, Handed, Spent, Time, handle};
use flow::{Has, Source, compile};
use store::WorkNumber;
use tokio::sync::Mutex;

use super::*;
use crate::git::tests::starts::{counted, made};
use crate::git::tests::{Repo, commit, run};
use crate::host::fake::Fake;

const WORK: WorkNumber = WorkNumber(1);

/// The block of main, in the words the repository's own gives it (`flow/data/main.toml`).
const MAIN_BLOCK: &str = r#"
from = "main"
shown = true

[writes]
text = "The main branch {main} is at {head}."
"#;

/// A flow whose work follows main where its line `keeper` says this: `make` makes the work's directory by the act
/// `place` once the owner writes `begin`, and `keep`, on that line, runs on what the owner writes in `events`. The
/// watch of main writes `main`, and the design tree `tree`, which no cell watches; the page shows what no cell reads.
fn following(line: &str) -> Compiled {
    let make = "title = \"Make\"\nkind = \"engine\"\nact = \"place\"\nwatches = [\"begin\"]\noutputs = [\"place\"]\n";
    let keep = r#"
        title = "Keep"
        kind = "agent"
        line = "keeper"
        task = "Keep the work."
        watches = ["events"]
        outputs = ["notes"]

        [kinds]
        events = "latest"
    "#;
    let files = [
        ("lines/keeper.toml", line),
        ("blocks/begin.toml", "from = \"owner\"\n"),
        ("blocks/events.toml", "from = \"owner\"\n"),
        ("blocks/place.toml", "shown = true\n"),
        ("blocks/notes.toml", "shown = true\n"),
        ("blocks/main.toml", MAIN_BLOCK),
        ("blocks/tree.toml", "from = \"tree\"\nshown = true\n"),
    ];
    let source = Source {
        flow: "name = \"following\"\norder = [\"make\", \"keep\"]\n[limits]\nruns = 3\nreturns = 2\ncalls = 3\nleaves = 3\n"
            .to_string(),
        cells: [("make", make), ("keep", keep)]
            .iter()
            .map(|(id, text)| (id.to_string(), text.to_string()))
            .collect(),
        files: files.iter().map(|(p, t)| (p.to_string(), t.to_string())).collect(),
    };
    let has = Has {
        sources: ["main".to_string(), "tree".to_string()].into(),
        acts: [PLACE.to_string()].into(),
        ..Default::default()
    };
    compile(&source, &has)
        .unwrap_or_else(|faults| panic!("the definition does not compile: {}", test_support::short(&faults)))
}

/// The line of a work that follows main and only reads.
const FOLLOWS: &str = "reads_only = true\nfollows_main = true\n";

/// A work on the flow, taken through the engine's loop.
struct W {
    flow: Compiled,
    work: Work,
    clock: u64,
}

impl W {
    fn new() -> Self {
        W {
            flow: following(FOLLOWS),
            work: Work::default(),
            clock: 1_800_000_000_000,
        }
    }

    fn on(&mut self, event: Event) -> Vec<Effect> {
        let now = Time(self.clock);
        self.clock += 1000;
        handle(&self.flow, &mut self.work, now.into(), event).expect("the event is taken")
    }

    /// The watch of main says main's head is this commit, in the words of the block of main: no cell watches it.
    fn main_at(&mut self, head: &str) {
        let content = format!("The main branch main is at {head}.");
        self.on(Event::Wrote {
            block: "main".into(),
            by: Outsider::Outside,
            content,
            matters: true,
            value: None,
        });
    }

    /// The owner writes in `events`, which runs `keep`: the run it begins.
    fn keeps(&mut self) -> RunId {
        let effects = self.on(Event::Wrote {
            block: "events".into(),
            by: Outsider::Person,
            content: "Something happened.".to_string(),
            matters: true,
            value: None,
        });
        match effects.as_slice() {
            [Effect::Round { run, cell, .. }] if cell.as_str() == "keep" => *run,
            other => panic!("not one round of keep: {other:?}"),
        }
    }

    /// The run's round of `keep` hands in its notes.
    fn kept(&mut self, run: RunId) {
        let notes = Handed {
            block: BlockId::from("notes"),
            content: "Noted.".to_string(),
            matters: true,
            value: None,
        };
        self.on(Event::Returned {
            run,
            came: Came::hands_in(vec![notes]),
            spent: Spent::NOTHING,
        });
    }
}

/// The repository with a design tree on main, and the work's directory that `place` made at main's head: the place and
/// main's head.
async fn placed(repo: &Repo) -> (Place, String) {
    std::fs::create_dir_all(repo.project.repo.join("design")).expect("the tree's directory is made");
    let main = commit(&repo.project.repo, "design/rules.md", "# Rules\n");
    let place = repo.place(WORK);
    let placed = crate::acts::make_place(
        &repo.project,
        &Fake::new(&main),
        &place,
        &Mutex::new(()),
        &crate::held::Stop::never(),
    )
    .await
    .expect("the directory is made");
    assert_eq!(placed.at, main);
    (place, main)
}

/// Whether the directory is on a branch: git names what its HEAD is on, and `HEAD` where it is on none.
fn on_a_branch(place: &Place) -> bool {
    run(&place.dir, &["rev-parse", "--symbolic-full-name", "HEAD"]) != "HEAD"
}

// A run's rounds see the head of main the records kept as its first round began: a version the watch of main writes
// while the run goes on is the next run's. Fails where the head is read from the latest version whatever the run, which
// would move the directory under a run between its rounds.
#[test]
fn a_run_sees_the_head_of_main_kept_as_it_began_and_the_next_run_the_head_kept_since() {
    let (one, two) = ("1".repeat(40), "2".repeat(40));
    let mut w = W::new();
    let early = w.keeps();
    assert_eq!(
        head_of_main(&w.flow, &w.work, early, "main"),
        Ok(None),
        "no head is known yet"
    );
    w.kept(early);
    w.main_at(&one);
    let keeping = w.keeps();
    assert_eq!(head_of_main(&w.flow, &w.work, keeping, "main"), Ok(Some(one.clone())));
    w.main_at(&two);
    assert_eq!(
        head_of_main(&w.flow, &w.work, keeping, "main"),
        Ok(Some(one)),
        "the run keeps the head it began with"
    );
    w.kept(keeping);
    let next = w.keeps();
    assert_eq!(head_of_main(&w.flow, &w.work, next, "main"), Ok(Some(two)));
}

// A version of the block of main that its words do not give a commit back from is said, not taken for no head.
#[test]
fn a_version_of_main_that_gives_no_commit_is_said() {
    let mut w = W::new();
    w.main_at("not a commit");
    let keeping = w.keeps();
    let said = head_of_main(&w.flow, &w.work, keeping, "main").expect_err("no commit is given");
    assert!(said.contains("not a commit"), "{said}");
}

// Before a new run of a cell on a line that follows main, its directory is put at the head of main the run is to see:
// HEAD is main's own commit, so no commit was made, the directory is on no branch, and no branch was made. Fails before
// the directory follows main: nothing moves it, and it stays at the commit `place` made it at.
#[tokio::test]
async fn before_a_new_run_the_directory_moves_to_mains_new_head_with_no_merge_commit_and_no_branch() {
    let repo = Repo::new("true");
    let (place, made_at) = placed(&repo).await;
    let moved_to = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    let mut w = W::new();
    w.main_at(&moved_to);
    let keeping = w.keeps();
    let followed = follow(&repo.project, &place, (&w.flow, &w.work, keeping)).await;
    assert_eq!(followed, Ok(true), "the directory is moved");
    assert_eq!(run(&place.dir, &["rev-parse", "HEAD"]), moved_to);
    assert_ne!(moved_to, made_at);
    assert!(
        place.dir.join("weather.txt").is_file(),
        "the directory holds main's new file"
    );
    assert!(!on_a_branch(&place), "the directory is on no branch");
    let branches = run(
        &repo.project.repo,
        &["for-each-ref", "--format=%(refname)", "refs/heads"],
    );
    assert_eq!(branches, "refs/heads/main", "no branch is made");
    assert_eq!(kept(&place).await, Ok(Some(moved_to)), "where it was put is kept");
}

// Where main has not moved since the engine last put the directory at its head, as since `place` made it, the round's
// run starts no program for the directory; nor does a later round of a run that moved it. Fails where the directory's
// commit is asked of git before each run, which would start a program each time a round of the architect begins.
#[tokio::test]
async fn where_main_has_not_moved_no_program_is_started_for_the_directory() {
    let repo = Repo::new("true");
    let (place, made_at) = placed(&repo).await;
    let mut w = W::new();
    w.main_at(&made_at);
    let keeping = w.keeps();
    let (followed, starts) = counted(&repo, follow(&repo.project, &place, (&w.flow, &w.work, keeping))).await;
    assert_eq!(followed, Ok(false));
    made(&starts, &[]);
    w.kept(keeping);
    // Main moves: the next run moves the directory, and the round after it of the same run starts nothing more.
    let moved_to = commit(&repo.project.repo, "weather.txt", "Sunny.\n");
    w.main_at(&moved_to);
    let next = w.keeps();
    let followed = follow(&repo.project, &place, (&w.flow, &w.work, next)).await;
    assert_eq!(followed, Ok(true));
    let (again, starts) = counted(&repo, follow(&repo.project, &place, (&w.flow, &w.work, next))).await;
    assert_eq!(again, Ok(false));
    made(&starts, &[]);
}

// The design tree of a work that follows main is read at the commit its directory holds, which is on no branch, and
// the read after a move sees the tree main has now. Fails where the read names the work's branch, which the work does
// not have.
#[tokio::test]
async fn the_design_tree_of_a_work_that_follows_main_is_read_where_its_directory_stands() {
    let repo = Repo::new("true");
    let (place, made_at) = placed(&repo).await;
    let reading = crate::branch::Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: repo.project.identity.clone(),
    };
    let flow = following(FOLLOWS);
    let mut looking = crate::branch::Looking::of(&flow, &Work::default(), reading, None);
    let read = looking.read(&place).await.expect("the directory is read");
    let [(block, first)] = read.as_slice() else {
        panic!("not one version: {read:?}");
    };
    assert_eq!(block.as_str(), "tree");
    assert_eq!(crate::tree::commit_of(first), Some(made_at));
    let moved_to = commit(&repo.project.repo, "design/more.md", "# More\n");
    moved(&repo.project, &place, &moved_to)
        .await
        .expect("the directory is moved");
    let read = looking.read(&place).await.expect("the directory is read again");
    assert_eq!(read.len(), 1, "the tree changed: {read:?}");
    assert_eq!(crate::tree::commit_of(&read[0].1), Some(moved_to));
}

// A flow whose work follows main has what its directory needs: a cell of `place`, every agent cell on a line that
// follows main and only reads, none taking main in, no act or block of a branch, and a block of main whose words give
// the head back. Each lack is said; a flow that does not follow main is not looked at.
#[test]
fn a_flow_whose_work_follows_main_is_held_to_what_its_directory_needs() {
    assert_eq!(faults(&following(FOLLOWS)), Vec::<String>::new());
    let one = |flow: &Compiled, part: &str| {
        let faults = faults(flow);
        assert!(faults.len() == 1 && faults[0].contains(part), "{part}: {faults:?}");
    };
    one(
        &following("follows_main = true\n"),
        "does not both follow main and only read",
    );
    let mut taking = following(FOLLOWS);
    (taking.cells.iter_mut().find(|c| c.id.as_str() == "keep"))
        .expect("keep")
        .takes_main = true;
    one(&taking, "takes main in by a merge");
    let mut starting = following(FOLLOWS);
    (starting.cells.iter_mut().find(|c| c.id.as_str() == "make"))
        .expect("make")
        .act = Some("start".to_string());
    let faults_of_start = faults(&starting);
    assert!(
        faults_of_start
            .iter()
            .any(|f| f.contains("act start, which works on a branch"))
            && faults_of_start
                .iter()
                .any(|f| f.contains("no cell of it is the act place")),
        "{faults_of_start:?}"
    );
    let mut no_main = following(FOLLOWS);
    no_main.blocks.remove(&BlockId::from("main"));
    one(&no_main, "has no block of main");
    let mut with_head = following(FOLLOWS);
    let head = with_head
        .blocks
        .get_mut(&BlockId::from("tree"))
        .expect("the tree's block");
    head.writers.outside = Some(crate::head::HEAD.to_string());
    one(&with_head, "a block of the work's head");
    let not_following = following("reads_only = true\n");
    let mut plain = not_following.clone();
    (plain.cells.iter_mut()).for_each(|cell| cell.act = None);
    assert_eq!(faults(&plain), Vec::<String>::new());
    one(&not_following, "does not both follow main and only read");
}
