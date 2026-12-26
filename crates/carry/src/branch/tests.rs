//! What the engine reads of a work's branch, against a repository made for each test: the design tree and the work's
//! head read in one step, each a version only where it changed, and what a round is given between versions. Each test
//! makes a repository of a few commits and runs a few dozen git commands, in well under a second.

use std::path::Path;

use decide::{
    BlockId, Cause, Finished, HaltId, Halted, Outsider, Records, Returned, Round, RunId, Seq, Started, Written,
};
use store::WorkNumber;

use super::*;
use crate::git::tests::{Repo, commit, run};
use crate::git::{self, Place};

const WORK: WorkNumber = WorkNumber(1);

/// A flow of one cell, given the design tree and the work's head and run by a request.
fn reading_the_branch() -> Compiled {
    reading_the_branch_on("")
}

/// The same flow, its cell's line written in a file of this text.
fn reading_the_branch_on(line: &str) -> Compiled {
    reading_cells(line, &["read"])
}

/// The same flow with these cells, each the cell above, in this order.
fn reading_cells(line: &str, cells: &[&str]) -> Compiled {
    let order = cells.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
    let flow = format!(
        r#"
name = "tiny"
order = [{order}]

[limits]
runs = 10
returns = 10
calls = 10
leaves = 3
"#
    );
    let files = [
        ("lines/engineer.toml", line),
        ("blocks/tree.toml", "from = \"tree\"\n"),
        ("blocks/head.toml", "from = \"head\"\n"),
        ("blocks/request.toml", "from = \"owner\"\n"),
    ];
    let cell = r#"
title = "Read"
kind = "agent"
line = "engineer"
task = "Read the tree and the change."
watches = ["request"]
reads = ["tree", "head"]
outputs = []

[kinds]
request = "latest"
tree = "last_and_latest"
head = "last_and_latest"
"#;
    let source = flow::Source {
        flow,
        cells: cells.iter().map(|c| (c.to_string(), cell.to_string())).collect(),
        files: test_support::texts(&files),
    };
    let has = flow::Has {
        sources: [tree::TREE.to_string(), head::HEAD.to_string()].into_iter().collect(),
        ..Default::default()
    };
    flow::compile(&source, &has).expect("the flow compiles")
}

/// The words the flows give the command that shows a change of the head in, as `agents/message/given.toml` does.
const COMMAND: &str = "`git diff {from} {to}`";

/// What the branch's data are read with in the tests' repository.
fn reading() -> Reading {
    Reading {
        tree: "design/".to_string(),
        main: "refs/heads/main".to_string(),
        paths: Default::default(),
        identity: Default::default(),
    }
}

/// A started work.
async fn started() -> (Repo, Place) {
    let repo = Repo::new("true");
    let started = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap();
    (repo, started.place)
}

/// Writes the file in a directory of the worktree, commits it, and gives the commit.
fn write(dir: &Path, file: &str, text: &str) -> String {
    let path = dir.join(file);
    std::fs::create_dir_all(path.parent().expect("a directory")).expect("the directory is made");
    std::fs::write(&path, text).expect("the file is written");
    run(dir, &["add", file]);
    run(dir, &["commit", "-q", "-m", &format!("Write {file}")]);
    run(dir, &["rev-parse", "HEAD"])
}

/// The blocks of the new versions a read gives.
fn blocks(new: &[(BlockId, String)]) -> Vec<&str> {
    new.iter().map(|(block, _)| block.as_str()).collect()
}

// One step reads the design tree and the work's head: a commit of the tree makes a version of each, one of another
// file of the head alone, and a branch that holds no change of its own, or none since, makes none.
#[tokio::test]
async fn the_tree_and_the_head_are_read_in_one_step_each_a_version_only_where_it_changed() {
    let (_repo, place) = started().await;
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    assert_eq!(looking.read(&place).await.unwrap(), Vec::new());
    assert_eq!(looking.head(), None, "the branch holds no change of its own");
    let designed = write(&place.dir, "design/a.md", "One.\n");
    let new = looking.read(&place).await.unwrap();
    assert_eq!(blocks(&new), ["head", "tree"]);
    assert_eq!(new[0].1, designed);
    assert_eq!(looking.head(), Some(designed.as_str()));
    let built = commit(&place.dir, "farewell.txt", "Bye.\n");
    assert_eq!(
        looking.read(&place).await.unwrap(),
        [(BlockId::from("head"), built.clone())]
    );
    assert_eq!(looking.read(&place).await.unwrap(), Vec::new(), "nothing changed since");
    // A look begun from the work as it is kept starts from what its latest versions say.
    let mut work = Work::default();
    for (at, (block, content)) in [(1, ("head", built.clone())), (2, ("tree", String::from("x -")))] {
        work.contents.insert((BlockId::from(block), Seq(at)), content.into());
        work.records.push_written(Written {
            block: BlockId::from(block),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at: Seq(at),
        });
    }
    let mut again = Looking::of(&reading_the_branch(), &work, reading(), None);
    assert_eq!(blocks(&again.read(&place).await.unwrap()), ["tree"]);
    assert_eq!(again.head(), Some(built.as_str()));
}

// A branch that cannot be read is an error to whoever asks what it holds, to hand in as a round ends, and not a list of
// no new versions, which would take the round for one that changed nothing. The worktree is taken away, which no git
// command run in it can read. Fails where a failed read is given as nothing new.
#[tokio::test]
async fn a_branch_that_cannot_be_read_is_an_error_to_hand_in_and_not_a_list_of_nothing_new() {
    let (_repo, place) = started().await;
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    write(&place.dir, "design/a.md", "One.\n");
    std::fs::remove_dir_all(&place.dir).expect("the worktree is taken away");
    let why = looking.handed_in(&place).await.expect_err("the read fails");
    assert!(!why.is_empty(), "the error says why");
}

// A branch that cannot be read is an error to whoever tells the round what the outside wrote, as the round of a line that
// only reads ends and as the first round takes main in, and not a read that told nothing: no other read of the branch
// follows the first for such a round, so that nothing else would say it. The worktree is taken away. Fails where the
// read's failure is printed and given as done, which tells nothing.
#[tokio::test]
async fn a_branch_that_cannot_be_read_is_an_error_to_tell_and_not_a_read_that_told_nothing() {
    let (_repo, place) = started().await;
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    write(&place.dir, "design/a.md", "One.\n");
    std::fs::remove_dir_all(&place.dir).expect("the worktree is taken away");
    let (to, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let teller = service::RoundReply::new(WORK, RunId(1), to).teller();
    for for_round in [false, true] {
        let why = looking
            .tell(&place, &teller, for_round)
            .await
            .expect_err("the read fails");
        assert!(!why.is_empty(), "the error says why");
    }
    assert!(heard.try_recv().is_err(), "nothing is told of what could not be read");
}

// A head that cannot be kept under the engine's own reference is not taken as read, and says why: it would be lost with
// its branch while the work held it as read. Once it can be kept, the next read takes it. Fails where the failure of
// keeping it is dropped, or the version is taken though it was not kept. A reference is made under the one the head is
// kept under, so that git cannot make that one.
#[tokio::test]
async fn a_head_that_cannot_be_kept_is_not_taken_and_is_taken_by_the_read_after_it_can() {
    let (repo, place) = started().await;
    let r = &repo.project.repo;
    let head = commit(&place.dir, "farewell.txt", "Bye.\n");
    let under = format!("refs/wf-agents/{}/in", place.branch);
    run(r, &["update-ref", &under, &head]);
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    let why = looking.read(&place).await.expect_err("the head cannot be kept");
    assert!(why.contains(&place.branch), "{why}");
    run(r, &["update-ref", "-d", &under]);
    let read = looking.read(&place).await.unwrap();
    let contents: Vec<&str> = read.iter().map(|(_, content)| content.as_str()).collect();
    assert_eq!(contents, [head.as_str()]);
}

// Each new head is kept under the engine's own reference as it is read, so that what the work committed outlives its
// worktree and its branch, and git's collecting of what no reference holds.
#[tokio::test]
async fn each_new_head_is_kept_under_the_engines_own_reference_and_outlives_the_branch() {
    let (repo, place) = started().await;
    let kept = format!("refs/wf-agents/{}", place.branch);
    let resolves = |reference: &str| {
        let verify = ["rev-parse", "--verify", "--quiet", reference];
        let output = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo.project.repo)
            .args(verify)
            .output()
            .expect("git runs");
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
    };
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    looking.read(&place).await.unwrap();
    assert_eq!(
        resolves(&kept),
        None,
        "a branch with no change of its own keeps nothing"
    );
    let first = commit(&place.dir, "farewell.txt", "Bye.\n");
    looking.read(&place).await.unwrap();
    assert_eq!(resolves(&kept), Some(first));
    let second = commit(&place.dir, "farewell.txt", "Goodbye.\n");
    looking.read(&place).await.unwrap();
    assert_eq!(resolves(&kept).as_deref(), Some(second.as_str()));
    git::remove(&repo.project, &place).await.unwrap();
    run(&repo.project.repo, &["branch", "-D", &place.branch]);
    run(&repo.project.repo, &["gc", "-q", "--prune=now"]);
    let object = format!("{second}^{{commit}}");
    assert_eq!(
        resolves(&object).as_deref(),
        Some(second.as_str()),
        "the commit outlives the branch"
    );
}

// A round is given what changed in the tree and the head to the latest version from the version named of each, as the
// round may be told it, and git is asked of no other earlier version. Fails where what changed is told from another
// version, or from every earlier one, which asks git once for each.
#[tokio::test]
async fn a_round_is_given_what_changed_from_the_version_named_of_the_tree_and_the_head_to_the_latest() {
    let (repo, place) = started().await;
    let dir = &place.dir;
    let first = write(dir, "design/a.md", "One.\n");
    let second = write(dir, "design/b.md", "Two.\n");
    let third = write(dir, "design/c.md", "Three.\n");
    let mut work = Work::default();
    work.records.push_started(Started {
        run: RunId(1),
        cell: "read".into(),
        at: Seq(0),
        because: Vec::new(),
        basis: Default::default(),
    });
    let of_tree = |commit: &str| format!("{commit} {}", run(dir, &["rev-parse", &format!("{commit}:design")]));
    let mut at = 0;
    for commit in [&first, &second, &third] {
        for (block, content) in [("tree", of_tree(commit)), ("head", commit.to_string())] {
            at += 1;
            work.contents.insert((BlockId::from(block), Seq(at)), content.into());
            work.records.push_written(Written {
                block: BlockId::from(block),
                by: Outsider::Outside,
                matters: true,
                value: None,
                said_to: None,
                exchange: None,
                empty: false,
                at: Seq(at),
            });
        }
    }
    let (tree, head) = (BlockId::from("tree"), BlockId::from("head"));
    let since = [(tree.clone(), Seq(1)), (head.clone(), Seq(4))].into_iter().collect();
    let looked = changes(
        (&reading_the_branch(), &work),
        (RunId(1), 1),
        (&repo.project, &place),
        (&reading(), COMMAND),
        &since,
    )
    .await
    .unwrap();
    let expected = [
        ((tree, Seq(1)), "design/b.md\ndesign/c.md".to_string()),
        ((head.clone(), Seq(4)), format!("`git diff {second} {third}`")),
    ];
    assert_eq!(looked.changes, expected.into_iter().collect());
    // The whole change of the head's latest version is from the main it holds, which is where the work started.
    let main = run(dir, &["merge-base", "refs/heads/main", &third]);
    let whole = [(head, format!("`git diff {main} {third}`"))];
    assert_eq!(looked.against, whole.into_iter().collect());
}

/// The records of a work whose run 1 of the cell `read` was told each of these commits as a version of the work's head,
/// the first at place 1.
fn head_versions(commits: &[&str], started: bool) -> Work {
    let mut work = Work::default();
    if started {
        work.records.push_started(Started {
            run: RunId(1),
            cell: "read".into(),
            at: Seq(0),
            because: Vec::new(),
            basis: Default::default(),
        });
    }
    for (index, commit) in commits.iter().enumerate() {
        let at = Seq(index as u64 + 1);
        work.contents
            .insert((BlockId::from("head"), at), commit.to_string().into());
        work.records.push_written(Written {
            block: BlockId::from("head"),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at,
        });
    }
    work
}

// A round of a cell given the work's head works out the main the head holds once, whether it is also told what changed
// since a version or not, and a round of no cell given it works out none: the whole change and the change since one are
// worked out from the same main. Fails where the main is worked out again for the change, or for a work whose cell is
// not known.
#[tokio::test]
async fn the_main_the_head_holds_is_worked_out_once_for_a_round() {
    use crate::git::tests::starts::{counted, made};
    let (repo, place) = started().await;
    let first = write(&place.dir, "farewell.txt", "Bye.\n");
    let second = write(&place.dir, "weather.txt", "Sunny.\n");
    let flow = reading_the_branch();
    let (project, reading) = (&repo.project, reading());
    let at = (project, &place);
    let none = BTreeSet::new();
    let one: BTreeSet<_> = [(BlockId::from("head"), Seq(1))].into_iter().collect();
    let work = head_versions(&[&first, &second], true);
    let main = run(&place.dir, &["merge-base", "refs/heads/main", &second]);
    let (looked, starts) = counted(
        &repo,
        changes((&flow, &work), (RunId(1), 1), at, (&reading, COMMAND), &none),
    )
    .await;
    let looked = looked.unwrap();
    assert!(looked.changes.is_empty());
    assert_eq!(
        looked.against.get(&BlockId::from("head")),
        Some(&format!("`git diff {main} {second}`"))
    );
    made(&starts, &[("git read", 3)]);
    // The change since the first version is worked out from the same main: the one start beside the look at the
    // first version's main, which it is compared with.
    let (looked, starts) = counted(
        &repo,
        changes((&flow, &work), (RunId(1), 1), at, (&reading, COMMAND), &one),
    )
    .await;
    let looked = looked.unwrap();
    assert_eq!(
        looked.changes.get(&(BlockId::from("head"), Seq(1))),
        Some(&format!("`git diff {first} {second}`"))
    );
    assert_eq!(
        looked.against.get(&BlockId::from("head")),
        Some(&format!("`git diff {main} {second}`"))
    );
    made(&starts, &[("git read", 4)]);
    // A work whose cell is not known is given no head: nothing is worked out for it.
    let unknown = head_versions(&[&first, &second], false);
    let (looked, starts) = counted(
        &repo,
        changes((&flow, &unknown), (RunId(1), 1), at, (&reading, COMMAND), &none),
    )
    .await;
    assert_eq!(looked.unwrap(), Looked::default());
    made(&starts, &[]);
}

// What changed since a version of the head is worked out from the main the round worked out for the head. Where the
// round worked out none, because its cell is not given the head, asking what changed is an error, and git is started
// for nothing. Fails where the main is looked up again for the change.
#[tokio::test]
async fn a_change_asked_of_a_head_the_round_worked_no_main_out_for_is_an_error_and_starts_no_git() {
    use crate::git::tests::starts::{counted, made};
    let (repo, place) = started().await;
    let first = write(&place.dir, "farewell.txt", "Bye.\n");
    let second = write(&place.dir, "weather.txt", "Sunny.\n");
    let unknown = head_versions(&[&first, &second], false);
    let one: BTreeSet<_> = [(BlockId::from("head"), Seq(1))].into_iter().collect();
    let at = (&repo.project, &place);
    let (looked, starts) = counted(
        &repo,
        changes(
            (&reading_the_branch(), &unknown),
            (RunId(1), 1),
            at,
            (&reading(), COMMAND),
            &one,
        ),
    )
    .await;
    let why = looked.unwrap_err();
    assert!(why.contains("was not worked out"), "{why}");
    made(&starts, &[]);
}

// The engine compares the versions of each datum of the branch itself, as git compares them: the tree's and the head's,
// and no text's.
#[test]
fn each_datum_of_the_branch_is_compared_by_the_engine_itself() {
    let expected = [BlockId::from("head"), BlockId::from("tree")];
    assert_eq!(compared(&reading_the_branch()), expected.into_iter().collect());
}

/// The records of a work whose one cell, `read`, has a run that asked for a call, 7, as its round ended; the call has
/// no result. With `entered`, the cell was entered again for the result, and that run finished asking for no call.
fn asked_for_a_call(entered: bool) -> Work {
    let (run, call) = (RunId(1), HaltId(7));
    let mut records = Records::default();
    records.push_started(Started {
        run,
        cell: "read".into(),
        at: Seq(1),
        because: Vec::new(),
        basis: Default::default(),
    });
    records.push_rounds(Round { run, at: Seq(2) });
    records.push_returned(Returned {
        run,
        at: Seq(3),
        ended: decide::Ending::CameBack,
        calls_line: None,
        failed: None,
    });
    records.push_halted(Halted {
        halt: call,
        run,
        on: None,
        at: Seq(4),
    });
    records.push_finished(Finished {
        run,
        at: Seq(5),
        writes: Vec::new(),
        dealt_with: Some(Vec::new()),
        waits_for: None,
        waits_for_questions: None,
    });
    if entered {
        let run = RunId(2);
        records.push_done(decide::Done { halt: call, at: Seq(6) });
        records.push_started(Started {
            run,
            cell: "read".into(),
            at: Seq(7),
            because: vec![Cause::Results { halts: vec![call] }],
            basis: Default::default(),
        });
        records.push_rounds(Round { run, at: Seq(8) });
        records.push_returned(Returned {
            run,
            at: Seq(9),
            ended: decide::Ending::CameBack,
            calls_line: None,
            failed: None,
        });
        records.push_finished(Finished {
            run,
            at: Seq(10),
            writes: Vec::new(),
            dealt_with: Some(vec!["request".into()]),
            waits_for: None,
            waits_for_questions: None,
        });
    }
    Work {
        records,
        ..Work::default()
    }
}

/// `work` with a run, `run`, of this cell, entered for the results of its calls (`results`) or for nothing, that has
/// not finished.
fn entered(mut work: Work, run: u64, cell: &str, results: &[HaltId]) -> Work {
    let run = RunId(run);
    let because = if results.is_empty() {
        Vec::new()
    } else {
        vec![Cause::Results {
            halts: results.to_vec(),
        }]
    };
    work.records.push_started(Started {
        run,
        cell: cell.into(),
        at: Seq(20),
        because,
        basis: Default::default(),
    });
    work.records.push_rounds(Round { run, at: Seq(21) });
    work
}

/// `work` with the cell `cell` having asked for the call `call` in its run `run`, which finished, the call having no
/// result.
fn asked_by(mut work: Work, run: u64, cell: &str, call: u64) -> Work {
    let (run, call) = (RunId(run), HaltId(call));
    work.records.push_started(Started {
        run,
        cell: cell.into(),
        at: Seq(11),
        because: Vec::new(),
        basis: Default::default(),
    });
    work.records.push_rounds(Round { run, at: Seq(12) });
    work.records.push_returned(Returned {
        run,
        at: Seq(13),
        ended: decide::Ending::CameBack,
        calls_line: None,
        failed: None,
    });
    work.records.push_halted(Halted {
        halt: call,
        run,
        on: None,
        at: Seq(14),
    });
    work.records.push_finished(Finished {
        run,
        at: Seq(15),
        writes: Vec::new(),
        dealt_with: Some(Vec::new()),
        waits_for: None,
        waits_for_questions: None,
    });
    work
}

// What the branch holds beyond the records, the head and the design tree alike, is the cell's that may change the work
// while it waits for the results of the calls its round asked for: a read that writes from outside, a round that
// hands in what it committed and any other round reads none of it, whichever it is (decision
// a-version-read-at-a-rounds-end-is-that-rounds).
#[tokio::test]
async fn while_a_cell_that_may_change_the_work_waits_for_its_calls_no_read_takes_the_head_or_the_tree() {
    let (_repo, place) = started().await;
    let committed = write(&place.dir, "design/a.md", "One.\n");
    // A read that writes from outside, as a round that only reads ends with, one after taking main in, an act's.
    let waiting = asked_for_a_call(false);
    let mut looking = Looking::of(&reading_the_branch(), &waiting, reading(), None);
    assert!(looking.awaiting && looking.held);
    assert_eq!(looking.read_of(&place, looking.held, true).await.unwrap(), Vec::new());
    // A round of a line that may change the work, on the work of another cell, hands in nothing; and neither does the
    // waiting cell's own round, entered for the owner's words.
    let for_words = entered(waiting, 3, "read", &[]);
    let mut other = Looking::of(&reading_the_branch(), &for_words, reading(), Some(RunId(3)));
    assert!(other.awaiting);
    assert_eq!(other.handed_in(&place).await.unwrap(), Vec::new());
    assert_eq!(other.head(), None);
    // What the branch held is still all there for the run that ends the waiting, and it is told of nothing before.
    let results = [HaltId(7)];
    let mut done = asked_for_a_call(false);
    done.records.push_done(decide::Done {
        halt: HaltId(7),
        at: Seq(6),
    });
    let mut run = Looking::of(
        &reading_the_branch(),
        &entered(done, 4, "read", &results),
        reading(),
        Some(RunId(4)),
    );
    assert!(!run.awaiting, "the run entered for the results is not held back");
    assert!(run.held, "but a read that writes from outside still reads nothing");
    assert_eq!(run.read_of(&place, run.held, true).await.unwrap(), Vec::new());
    let handed = run.handed_in(&place).await.unwrap();
    let handed: Vec<_> = handed
        .into_iter()
        .map(|h| (h.block.as_str().to_string(), h.content))
        .collect();
    assert_eq!(handed.len(), 2, "the head and the tree");
    assert_eq!(handed[0], ("head".to_string(), committed));
    assert_eq!(handed[1].0, "tree");
}

// A tree change committed before the call is the waiting cell's as much as the head is: a round that only reads and ends
// meanwhile does not tell it as the outside's, and the run that ends the waiting hands it in.
#[tokio::test]
async fn a_tree_change_committed_before_the_call_is_not_told_as_the_outsides_meanwhile() {
    let (_repo, place) = started().await;
    write(&place.dir, "design/a.md", "One.\n");
    let mut meanwhile = Looking::of(&reading_the_branch(), &asked_for_a_call(false), reading(), None);
    assert_eq!(
        meanwhile.read_of(&place, meanwhile.held, true).await.unwrap(),
        Vec::new()
    );
    let mut ending = Looking::of(&reading_the_branch(), &asked_for_a_call(true), reading(), None);
    assert!(!ending.awaiting && !ending.held);
    assert_eq!(
        blocks(&ending.read_of(&place, ending.held, true).await.unwrap()),
        ["head", "tree"]
    );
}

// Where two cells that may change the work wait at once, the run of one entered for its results sees the other waiting
// and hands in nothing; the last to end hands in everything the branch holds.
#[tokio::test]
async fn where_two_cells_wait_the_first_run_to_end_hands_in_nothing_and_the_last_hands_in_the_head() {
    let (_repo, place) = started().await;
    let committed = write(&place.dir, "design/a.md", "One.\n");
    let flow = reading_cells("", &["read", "other"]);
    let both = asked_by(asked_for_a_call(false), 5, "other", 8);
    let first = entered(both.clone(), 6, "read", &[HaltId(7)]);
    let mut looking = Looking::of(&flow, &first, reading(), Some(RunId(6)));
    assert!(looking.awaiting, "the other cell still waits");
    assert_eq!(looking.handed_in(&place).await.unwrap(), Vec::new());
    // The first cell's run finished, and the other's is entered for its results: no cell but its own waits.
    let mut finished = first;
    finished.records.push_finished(Finished {
        run: RunId(6),
        at: Seq(22),
        writes: Vec::new(),
        dealt_with: Some(Vec::new()),
        waits_for: None,
        waits_for_questions: None,
    });
    finished.records.push_done(decide::Done {
        halt: HaltId(8),
        at: Seq(23),
    });
    let last = entered(finished, 9, "other", &[HaltId(8)]);
    let mut looking = Looking::of(&flow, &last, reading(), Some(RunId(9)));
    assert!(!looking.awaiting);
    let handed = looking.handed_in(&place).await.unwrap();
    assert_eq!(handed[0].content, committed);
}

// A return that deals with what an act of the engine's reads is held to leaving it new, and the round that gave it may
// not read the branch while another cell waits for results. What the branch holds new of the blocks the act reads is
// looked at then and taken as nothing: it is no version, keeps no head, and leaves the latest versions as they were, the
// run that ends the waiting handing in all of it (decision a-version-read-at-a-rounds-end-is-that-rounds).
#[tokio::test]
async fn a_commit_seen_while_another_cell_waits_makes_no_version_and_keeps_no_head() {
    let (repo, place) = started().await;
    let committed = write(&place.dir, "design/a.md", "One.\n");
    let waiting = entered(asked_for_a_call(false), 3, "read", &[]);
    let mut looking = Looking::of(&reading_the_branch(), &waiting, reading(), Some(RunId(3)));
    assert!(looking.awaiting());
    let (head, tree) = (BlockId::from("head"), BlockId::from("tree"));
    let seen = looking.seen(&place, std::slice::from_ref(&head)).await.unwrap();
    let seen: Vec<(&str, &str)> = seen.iter().map(|h| (h.block.as_str(), h.content.as_str())).collect();
    assert_eq!(seen, [("head", committed.as_str())]);
    // Only the blocks named are looked at: the design tree, new as well, is none of them.
    let seen = looking.seen(&place, std::slice::from_ref(&tree)).await.unwrap();
    assert_eq!(seen.iter().map(|h| h.block.as_str()).collect::<Vec<_>>(), ["tree"]);
    assert_eq!(looking.seen(&place, &[]).await.unwrap(), Vec::new());
    // Nothing was taken: no latest version, no round's hand-in, no head kept under the engine's reference.
    assert_eq!(looking.head(), None);
    assert_eq!(looking.handed_in(&place).await.unwrap(), Vec::new());
    let kept = format!("refs/wf-agents/{}", place.branch);
    let resolved = std::process::Command::new("git")
        .arg("-C")
        .arg(&repo.project.repo)
        .args(["rev-parse", "--verify", "--quiet", &kept])
        .output()
        .expect("git runs");
    assert!(!resolved.status.success(), "no head is kept for what was only seen");
}

// What the branch holds beyond the latest versions is all that is seen: after a read took them nothing is new, and a
// merge on top of the head that brings only main's code is no commit of the work's own.
#[tokio::test]
async fn nothing_is_seen_of_what_the_latest_versions_say_or_of_a_merge_that_brings_only_mains_code() {
    let (repo, place) = started().await;
    write(&place.dir, "design/a.md", "One.\n");
    let mut looking = Looking::of(&reading_the_branch(), &asked_for_a_call(true), reading(), None);
    assert_eq!(blocks(&looking.read(&place).await.unwrap()), ["head", "tree"]);
    let both = [BlockId::from("head"), BlockId::from("tree")];
    assert_eq!(
        looking.seen(&place, &both).await.unwrap(),
        Vec::new(),
        "the read took it"
    );
    commit(&repo.project.repo, "other.txt", "Good day.\n");
    run(&place.dir, &["merge", "--no-ff", "-q", "-m", "Take main in", "main"]);
    assert_eq!(
        looking.seen(&place, &both).await.unwrap(),
        Vec::new(),
        "main's code is not the work's"
    );
    let built = commit(&place.dir, "farewell.txt", "Bye.\n");
    let seen = looking.seen(&place, &both).await.unwrap();
    assert_eq!(seen.iter().map(|h| h.block.as_str()).collect::<Vec<_>>(), ["head"]);
    assert_eq!(seen[0].content, built);
}

// A cell on a line that only reads commits nothing, so what its calls leave open holds nothing back.
#[tokio::test]
async fn a_cell_that_only_reads_holds_nothing_back_while_it_waits_for_its_calls() {
    let reading_only = reading_the_branch_on("reads_only = true\n");
    let looking = Looking::of(&reading_only, &asked_for_a_call(false), reading(), None);
    assert!(!looking.awaiting && !looking.held);
}

// What the work's head changed between two of its versions, which a round is given as it begins, is worked out through
// the agent's merge of main on the branch, which runs a merge driver the repository's configuration names: the
// configuration is refused before that look, and the driver does not run.
#[tokio::test]
async fn a_merge_driver_named_before_a_round_refuses_the_look_at_what_the_head_changed() {
    let (repo, place) = started().await;
    let dir = &place.dir;
    let was = commit(dir, "greeting.txt", "Hello, you.\n");
    commit(&repo.project.repo, "greeting.txt", "Good day.\n");
    run(dir, &["merge", "-q", "-s", "ours", "-m", "Take main in", "main"]);
    let now = run(dir, &["rev-parse", "HEAD"]);
    let mut work = Work::default();
    work.records.push_started(Started {
        run: RunId(1),
        cell: "read".into(),
        at: Seq(0),
        because: Vec::new(),
        basis: Default::default(),
    });
    for (at, content) in [(1, was), (2, now)] {
        work.contents.insert((BlockId::from("head"), Seq(at)), content.into());
        work.records.push_written(Written {
            block: BlockId::from("head"),
            by: Outsider::Outside,
            matters: true,
            value: None,
            said_to: None,
            exchange: None,
            empty: false,
            at: Seq(at),
        });
    }
    let (program, marked) = (repo.data.join("driver"), repo.data.join("driver-ran"));
    crate::git::tests::marking(&program, &marked);
    std::fs::write(repo.project.repo.join(".git/info/attributes"), "* merge=x\n").unwrap();
    run(
        &repo.project.repo,
        &["config", "merge.x.driver", &program.display().to_string()],
    );
    let since = [(BlockId::from("head"), Seq(1))].into_iter().collect();
    let looked = changes(
        (&reading_the_branch(), &work),
        (RunId(1), 1),
        (&repo.project, &place),
        (&reading(), COMMAND),
        &since,
    )
    .await;
    assert!(!marked.exists(), "the merge driver was run");
    let refused = looked.expect_err("the look is refused");
    assert!(refused.contains("merge.x.driver"), "{refused}");
}

// What the work's branch holds before any commit of its own is no head, seen or read: a branch that starts from main's
// tip holds nothing new, and what is only in the worktree uncommitted is no commit. Reference: the doc of `head::read`
// ("none where there is no version yet and the branch holds no change of its own") and git's own account of a commit.
#[tokio::test]
async fn nothing_is_seen_of_a_branch_with_no_commit_of_its_own_and_none_of_what_is_not_committed() {
    let (_repo, place) = started().await;
    let looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    let both = [BlockId::from("head"), BlockId::from("tree")];
    assert_eq!(looking.seen(&place, &both).await.unwrap(), Vec::new());
    std::fs::create_dir_all(place.dir.join("design")).unwrap();
    std::fs::write(place.dir.join("design/a.md"), "One.\n").unwrap();
    std::fs::write(place.dir.join("loose.txt"), "Not committed.\n").unwrap();
    assert_eq!(looking.seen(&place, &both).await.unwrap(), Vec::new());
}

// The merge of main that W397's implementer made resolved two conflicts, so it is a commit of the work's own: the tree
// of a clean merge of its parents is not its tree. It is what the look sees as the head, not the commit under it.
// Reference: git itself: `git merge` stops at a conflict, and what the person commits to resolve it is a merge whose
// tree differs from the clean one (decision the-works-head-leaves-out-merges-of-mains-code).
#[tokio::test]
async fn a_merge_of_main_that_resolved_a_conflict_is_seen_as_the_works_own_commit() {
    let (repo, place) = started().await;
    let under = write(&place.dir, "shared.txt", "work\n");
    let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
    assert_eq!(blocks(&looking.read(&place).await.unwrap()), ["head"]);
    commit(&repo.project.repo, "shared.txt", "main\n");
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(&place.dir)
            .args(args)
            .output()
            .expect("git runs")
    };
    let merging = git(&["merge", "--no-ff", "-q", "-m", "Take main in", "main"]);
    assert!(
        !merging.status.success(),
        "the two sides changed one file: it stops at a conflict"
    );
    std::fs::write(place.dir.join("shared.txt"), "both\n").unwrap();
    run(&place.dir, &["add", "shared.txt"]);
    run(&place.dir, &["commit", "-q", "--no-edit"]);
    let merged = run(&place.dir, &["rev-parse", "HEAD"]);
    assert_ne!(merged, under);
    let head = [BlockId::from("head")];
    let seen = looking.seen(&place, &head).await.unwrap();
    assert_eq!(seen.len(), 1, "the resolved merge is new");
    assert_eq!(seen[0].content, merged);
}

/// The reason listed after three returns came in this order: run 1's first round, run 2's round while run 1 was at rest
/// with its return sent back, and run 1's second round. Each gave a reason for the same change of `file`; `back` makes
/// the return that keeps a reason with that change. Gives the text of the list `block`.
async fn listed_after_interleaved_returns(
    file: &str,
    block: &str,
    back: impl Fn(&str, String) -> work::Back,
) -> String {
    let repo = Repo::new("true");
    std::fs::create_dir_all(repo.project.repo.join("data")).expect("the directory is made");
    commit(&repo.project.repo, file, "one\n");
    let place = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap()
        .place;
    let head = commit(&place.dir, file, "two\n");
    let base = run(&repo.project.repo, &["rev-parse", "main"]);
    let change = crate::file_changes::change(&place, &base, &head, &[file.to_string()])
        .await
        .unwrap();
    let told = serde_json::to_string(&change.files[0].told).unwrap();
    let mut work = Work::default();
    for (key, why) in [(RunId(1), "First."), (RunId(2), "Second."), (RunId(1), "Third.")] {
        crate::reasons::tests::came_back(&mut work, key, back(why, told.clone()));
    }
    let mut lists = crate::reasons::Lists::of(&crate::reasons::tests::flow(), &work, crate::reasons::tests::paths());
    let new = lists
        .read(&place, ("refs/heads/main", Default::default()), &head, true)
        .await
        .unwrap();
    let text = new.into_iter().find(|(b, _)| *b == BlockId::from(block));
    text.expect("the list is written").1
}

/// A return that keeps these reasons and nothing else.
fn kept(
    expected: BTreeMap<String, work::Explained>,
    protected_reasons: BTreeMap<String, work::Reasoned>,
) -> work::Back {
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
        expected,
        protected_reasons: Box::new(protected_reasons),
        branch_tree: None,
    }
}

// Reference: the item's aim that a corrected reason reaches the review. The correction is the reason given last, also
// where the run that gives it is older than the run that gave the reason before it. Fails where the latest reason is
// taken by the runs' numbers, so that the next read of the branch puts the older reason back in the list.
#[tokio::test]
async fn the_reason_of_an_expected_value_given_last_is_listed_where_runs_returned_in_turns() {
    let text = listed_after_interleaved_returns("data/a.txt", "expected_files", |why, told| {
        let explained = work::Explained {
            why: why.to_string(),
            told,
            worktree: None,
        };
        kept([("data/a.txt".to_string(), explained)].into(), BTreeMap::new())
    })
    .await;
    assert_eq!(text, "`data/a.txt`: Third.");
}

// The same of a protected file's reason.
#[tokio::test]
async fn the_reason_of_a_protected_file_given_last_is_listed_where_runs_returned_in_turns() {
    let text = listed_after_interleaved_returns("AGENTS.md", "protected_reasons", |why, told| {
        let reasoned = work::Reasoned {
            why: Some(why.to_string()),
            told,
            worktree: None,
        };
        kept(BTreeMap::new(), [("AGENTS.md".to_string(), reasoned)].into())
    })
    .await;
    assert_eq!(text, "`AGENTS.md`: Third.");
}

/// A repository whose main holds `data/a.txt` with this text, and the work started on it.
async fn work_on_a_file(text: &str) -> (Repo, Place) {
    let repo = Repo::new("true");
    std::fs::create_dir_all(repo.project.repo.join("data")).expect("the directory is made");
    commit(&repo.project.repo, "data/a.txt", text);
    let place = git::start(&repo.project, &repo.place(WORK), "main", "main", ())
        .await
        .unwrap()
        .place;
    (repo, place)
}

/// A work whose first run returned the reason `why` for its change of `data/a.txt` as it is at `head`.
async fn reasoned_at(repo: &Repo, place: &Place, head: &str, why: &str) -> Work {
    let base = run(&repo.project.repo, &["rev-parse", "main"]);
    let change = crate::file_changes::change(place, &base, head, &["data/a.txt".to_string()])
        .await
        .unwrap();
    let explained = work::Explained {
        why: why.to_string(),
        told: serde_json::to_string(&change.files[0].told).unwrap(),
        worktree: None,
    };
    let mut work = Work::default();
    let back = kept([("data/a.txt".to_string(), explained)].into(), BTreeMap::new());
    crate::reasons::tests::came_back(&mut work, RunId(1), back);
    work
}

/// The entries of the lists written for `head` from the work's returns, each list read as the head is new.
async fn listed_at(place: &Place, work: &Work, head: &str) -> Vec<(BlockId, String)> {
    let mut lists = crate::reasons::Lists::of(&crate::reasons::tests::flow(), work, crate::reasons::tests::paths());
    lists
        .read(place, ("refs/heads/main", Default::default()), head, true)
        .await
        .unwrap()
}

/// The text of the list of expected values among those written, where it is written.
fn expected_text(new: &[(BlockId, String)]) -> Option<&str> {
    (new.iter())
        .find(|(block, _)| *block == BlockId::from("expected_files"))
        .map(|(_, text)| text.as_str())
}

/// Whether the list of expected values gives `why` as the reason of `data/a.txt`. It does not say what else the line
/// says of the file, so that the test is about the reason listed, not the words the line is written with.
fn gives_reason(new: &[(BlockId, String)], why: &str) -> bool {
    expected_text(new).is_some_and(|text| text.starts_with("`data/a.txt`") && text.ends_with(&format!(": {why}")))
}

// A change that also makes the file executable is another change: the reason given to the change of its contents alone
// does not stand for it, so the file is listed with no reason. Fails where a listed file's reason is taken from an entry
// of the same two blobs, which a change of the mode leaves as they were.
#[tokio::test]
async fn a_mode_change_added_to_a_reasoned_change_is_not_given_its_reason() {
    use std::os::unix::fs::PermissionsExt;
    let (repo, place) = work_on_a_file("one\n").await;
    let edited = commit(&place.dir, "data/a.txt", "two\n");
    let work = reasoned_at(&repo, &place, &edited, "First.").await;
    let at_edit = listed_at(&place, &work, &edited).await;
    assert!(gives_reason(&at_edit, "First."), "{at_edit:?}");

    std::fs::set_permissions(place.dir.join("data/a.txt"), std::fs::Permissions::from_mode(0o755)).unwrap();
    run(&place.dir, &["add", "data/a.txt"]);
    run(&place.dir, &["commit", "-q", "-m", "Make the file executable"]);
    let head = run(&place.dir, &["rev-parse", "HEAD"]);
    let new = listed_at(&place, &work, &head).await;
    assert_eq!(
        expected_text(&new),
        None,
        "the mode is a change of its own, with no reason: {new:?}"
    );
}

// The same line changed at another place is another change: a reason is told by its lines and by the content the file
// ends with, so the reason of the first line does not stand for the last, though both tell the same lines. Passes on
// main and here: it guards against a reason told by its lines alone.
#[tokio::test]
async fn a_reason_for_one_line_changed_is_not_given_to_the_same_line_changed_at_another_place() {
    let (repo, place) = work_on_a_file("b\nx\nb\n").await;
    let first = commit(&place.dir, "data/a.txt", "c\nx\nb\n");
    let work = reasoned_at(&repo, &place, &first, "First.").await;
    let at_first = listed_at(&place, &work, &first).await;
    assert!(gives_reason(&at_first, "First."), "{at_first:?}");

    let second = commit(&place.dir, "data/a.txt", "b\nx\nc\n");
    let new = listed_at(&place, &work, &second).await;
    assert_eq!(expected_text(&new), None, "the last line is another change: {new:?}");
}

// A change of the mode alone is a change of its own, listed with the reason given to it. Its two blobs are the same, so
// only the mode lines of its diff tell it. Passes on main and here: a change whose blobs are equal must still be listed.
#[tokio::test]
async fn a_change_of_the_mode_alone_is_listed_with_the_reason_given_to_it() {
    use std::os::unix::fs::PermissionsExt;
    let (repo, place) = work_on_a_file("one\n").await;
    std::fs::set_permissions(place.dir.join("data/a.txt"), std::fs::Permissions::from_mode(0o755)).unwrap();
    run(&place.dir, &["add", "data/a.txt"]);
    run(&place.dir, &["commit", "-q", "-m", "Make the file executable"]);
    let head = run(&place.dir, &["rev-parse", "HEAD"]);
    let work = reasoned_at(&repo, &place, &head, "Mode.").await;
    let new = listed_at(&place, &work, &head).await;
    assert!(gives_reason(&new, "Mode."), "{new:?}");
}

// The read that hands in what a round committed finds the tree of all the branch holds, which the limit of calls judges a
// change of the work by: an empty commit, and a change undone, give the tree had before; a commit that changes a file
// gives another; and a round that reads nothing, another cell waiting for its calls, finds none.
#[tokio::test]
async fn the_handing_read_finds_the_tree_of_the_branch_which_only_a_change_of_its_files_moves() {
    let (_repo, place) = started().await;
    async fn tree_of(place: &Place) -> String {
        let mut looking = Looking::of(&reading_the_branch(), &Work::default(), reading(), None);
        looking.handed_in(place).await.unwrap();
        looking.branch_tree().expect("the branch is read").to_string()
    }
    write(&place.dir, "a.txt", "One.\n");
    let one = tree_of(&place).await;
    assert_eq!(one, run(&place.dir, &["rev-parse", "HEAD^{tree}"]));
    run(&place.dir, &["commit", "-q", "--allow-empty", "-m", "Nothing"]);
    assert_eq!(tree_of(&place).await, one);
    write(&place.dir, "a.txt", "Two.\n");
    assert_ne!(tree_of(&place).await, one);
    write(&place.dir, "a.txt", "One.\n");
    assert_eq!(tree_of(&place).await, one);
    let mut held = Looking::of(&reading_the_branch(), &asked_for_a_call(false), reading(), None);
    held.handed_in(&place).await.unwrap();
    assert_eq!(held.branch_tree(), None);
}
