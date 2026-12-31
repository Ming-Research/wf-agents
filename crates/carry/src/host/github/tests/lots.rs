//! A lot on the GitHub host: the verdict on its commits searches those before the last for the first that fails, all at
//! once, each step running, as the lot's last work asks and on the commit a check branch of its own holds, only what failed the last commit by its own change,
//! and the whole check where that cannot be judged on the step's commit; and the lot lands by one atomic push of main and
//! each pull request's branch, which moves nothing where main moved. Each test here runs in well under a second alone, a
//! repository on disk and GitHub in memory, and is the only one that holds the runs of a step of the search.

use std::collections::{BTreeMap, BTreeSet};

use super::super::fast::{Request, Runs, Selection};
use super::super::lot::LotInput;
use super::red::runs;
use super::slow::{Case, SLOW, fast_in_turn, full};
use super::*;
use crate::acts::answering::Answering;
use crate::host::{Completion, Found, LotEntry, LotVerdict, Manifest, NewTest, Part, Verdict};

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
        batch: false,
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

/// The work's four commits, each made on the one before it on the work's branch.
async fn four(hub: &Hub) -> [String; 4] {
    let first = hub.committed().await;
    let place = hub.place();
    [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
        commit(&place.dir, "four.txt", "Four.\n"),
    ]
}

/// Has the search judge the first commit of the lot before the second: a later commit that passes clears those before
/// it, so a search that has the second's verdict first may stop the first's step before it asks for its run.
fn first_judged_first(hub: &Hub, commits: &[String]) {
    hub.github().goes_on_until_deleted(&commits[1], "-0");
}

/// The verdict on the lot's commits, as the round `asking` of the lot's last work, the hub's, asks for it.
pub(super) async fn lot_judged(hub: &Hub, commits: &[String], asking: Asking) -> LotVerdict {
    judge_entries(hub, &entries_for(commits), asking)
        .await
        .unwrap()
        .unwrap()
}

pub(super) fn entries_for(commits: &[String]) -> Vec<LotEntry> {
    commits
        .iter()
        .enumerate()
        .map(|(at, commit)| LotEntry {
            work: at as u64 + 1,
            item: at as u64 + 36,
            head: commit.clone(),
            commit: commit.clone(),
        })
        .collect()
}

async fn judge_entries(hub: &Hub, entries: &[LotEntry], asking: Asking) -> Result<Option<LotVerdict>, Failed> {
    let place = hub.place();
    let main = hub.main_on_github();
    crate::host::lot_verdict(
        &*hub.host,
        &branch(&place),
        entries,
        &main,
        (asking, &Mutex::new(())),
        &mut Stop::never(),
    )
    .await
}

pub(super) fn with_manifest(config: &mut Config) {
    config.ci.as_mut().unwrap().lot_input = Some("review_manifest".to_string());
}

/// The selected input of every dispatch, in dispatch order, beside the workflow and commit.
pub(super) fn manifest_inputs(hub: &Hub, name: &str) -> Vec<(String, String, Option<String>)> {
    hub.dispatched()
        .into_iter()
        .map(|asked| {
            let Asked::Dispatch { workflow, inputs, .. } = asked else {
                panic!("{asked:?}")
            };
            let input = |name: &str| {
                inputs
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
            };
            (workflow, input("commit").unwrap(), input(name))
        })
        .collect()
}

pub(super) fn assert_manifest_inputs(hub: &Hub, commits: &[String]) {
    let main = hub.main_on_github();
    let mut by_commit = BTreeMap::new();
    for (workflow, commit, value) in manifest_inputs(hub, "review_manifest") {
        if commit == main {
            assert_eq!(value, None, "{workflow} on main");
            continue;
        }
        let value = value.unwrap_or_else(|| panic!("{workflow} on {commit} has no manifest"));
        let at = commits.iter().position(|known| *known == commit).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&value).unwrap();
        let entries: Vec<_> = commits[..=at]
            .iter()
            .enumerate()
            .map(|(at, id)| serde_json::json!({"work":at + 1,"item":at + 36,"head":id,"commit":id}))
            .collect();
        assert_eq!(
            manifest["manifest"],
            serde_json::json!({"version":1,"base":main,"works":entries,"tail":commit})
        );
        assert_eq!(manifest["sha256"].as_str().unwrap().len(), 64);
        if let Some(first) = by_commit.insert(commit, value.clone()) {
            assert_eq!(
                value, first,
                "all runs on this commit have the same manifest and digest"
            );
        }
    }
}

#[test]
fn lot_manifest_prefixes_match_the_independent_sha256_examples() {
    let base = "a".repeat(40);
    let works = [(31, 71, "b", "1"), (12, 52, "c", "2"), (23, 63, "d", "3")];
    let entries = works.map(|(work, item, head, commit)| LotEntry {
        work,
        item,
        head: head.repeat(40),
        commit: commit.repeat(40),
    });
    let digests = [
        "02423083d2caa1ef950e12c558d4a3777034c1e811723b10e747291765b06aa7",
        "99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed",
        "d095542eccc90b508a3b4880afe89d2b49502b266adf322a73aab565cfca78f7",
    ];
    for (at, digest) in digests.into_iter().enumerate() {
        let works: Vec<_> = works[..=at]
            .iter()
            .map(|(work, item, head, commit)| {
                format!(
                    r#"{{"work":{work},"item":{item},"head":"{}","commit":"{}"}}"#,
                    head.repeat(40),
                    commit.repeat(40)
                )
            })
            .collect();
        let tail = entries[at].commit.as_str();
        let expected = format!(
            r#"{{"manifest":{{"version":1,"base":"{base}","works":[{}],"tail":"{tail}"}},"sha256":"{digest}"}}"#,
            works.join(",")
        );
        let input = LotInput::new("review_manifest", Manifest::new(&base, &entries[..=at]).unwrap()).unwrap();
        let mut inputs = Vec::new();
        input.add("ci.yml", &mut inputs).unwrap();
        assert_eq!(inputs, [("review_manifest".to_string(), expected)]);
    }
}

#[tokio::test]
async fn an_invalid_or_oversized_lot_manifest_is_refused_before_dispatch() {
    let hub = Hub::new().with(with_manifest);
    let head = hub.committed().await;
    let mut entry = entries_for(std::slice::from_ref(&head)).remove(0);
    entry.head = "bad".to_string();
    let invalid = judge_entries(&hub, &[entry.clone()], hub.round()).await.unwrap_err();
    assert!(invalid.why.contains("full lowercase Git object IDs"), "{invalid:?}");
    entry.head = head;
    let entries: Vec<_> = (1..=600)
        .map(|work| LotEntry {
            work,
            item: work + 600,
            ..entry.clone()
        })
        .collect();
    let oversized = judge_entries(&hub, &entries, hub.round()).await.unwrap_err();
    assert!(oversized.why.contains("65,535 characters"), "{oversized:?}");
    assert!(hub.dispatched().is_empty());
}

#[tokio::test]
async fn a_manifest_input_cannot_shadow_a_dispatch_input_with_different_case() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().unwrap().lot_input = Some("COMMIT".to_string());
    });
    let head = hub.committed().await;
    hub.green(&head);
    let entries = entries_for(std::slice::from_ref(&head));
    let verdict = judge_entries(&hub, &entries, hub.round()).await;
    assert!(hub.dispatched().is_empty(), "a colliding input reached dispatch");
    let problem = verdict.unwrap_err();
    assert!(
        problem.why.contains("COMMIT") && problem.why.contains("commit"),
        "{problem:?}"
    );
}

#[test]
fn the_dispatch_limit_counts_the_whole_escaped_input_map() {
    let base = "a".repeat(40);
    let entries = entries_for(std::slice::from_ref(&base));
    let input = LotInput::new("review_manifest", Manifest::new(&base, &entries).unwrap()).unwrap();
    let mut initial = vec![("other".to_string(), "\"\n".to_string())];
    input.add("ci.yml", &mut initial).unwrap();
    let map: BTreeMap<_, _> = initial.into_iter().collect();
    let remaining = 65_535 - serde_json::to_string(&map).unwrap().len();
    let exact = format!("\"\n{}", "a".repeat(remaining));
    let mut at_limit = vec![("other".to_string(), exact.clone())];
    input.add("ci.yml", &mut at_limit).unwrap();
    let mut above_limit = vec![("other".to_string(), format!("{exact}a"))];
    assert!(
        input
            .add("ci.yml", &mut above_limit)
            .unwrap_err()
            .why
            .contains("65,535")
    );
    let mut too_many: Vec<_> = (0..25).map(|n| (format!("input{n}"), String::new())).collect();
    assert!(
        input
            .add("ci.yml", &mut too_many)
            .unwrap_err()
            .why
            .contains("25 inputs")
    );
}

// A squash can make the same commit from two original heads, which the commit alone does not tell apart: the manifest
// names each work's original head, so a run asked for on that commit under one head is not the run for the other. The
// commit and the two heads are given to the host as the engine gives them, so that no squash is made here: that two
// heads squash to one commit is git's, and `acts::lots` holds the heads a squashed lot keeps.
#[tokio::test]
async fn the_same_commit_with_a_different_original_head_gets_a_new_run() {
    let hub = Hub::new().with(with_manifest);
    let commit = hub.committed().await;
    hub.green(&commit);
    let heads = ["a".repeat(40), "b".repeat(40)];
    let mut entries = entries_for(std::slice::from_ref(&commit));
    let asking = hub.round();
    for head in [&heads[0], &heads[1], &heads[1]] {
        entries[0].head.clone_from(head);
        judge_entries(&hub, &entries, asking).await.unwrap().unwrap();
    }
    let calls = calls(&hub);
    assert_eq!(calls.len(), 2, "the retry under the same head asks for nothing");
    assert_ne!(calls[0].2, calls[1].2);
    let manifests = manifest_inputs(&hub, "review_manifest");
    for (at, head) in heads.iter().enumerate() {
        let value: serde_json::Value = serde_json::from_str(manifests[at].2.as_ref().unwrap()).unwrap();
        assert_eq!(value["manifest"]["works"][0]["head"], *head);
        assert_eq!(value["manifest"]["tail"], commit);
    }
}

/// What the check branches hold each time a run is asked for, from now on, in the order the runs are asked for.
fn branches_at_dispatch(hub: &Hub) -> Arc<std::sync::Mutex<Vec<String>>> {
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
    held
}

/// Each run GitHub was asked for: its workflow, the commit it runs on and the value its call is named by.
fn calls(hub: &Hub) -> Vec<(String, String, String)> {
    (hub.dispatched().into_iter())
        .map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } => {
                let input = |name: &str| {
                    (inputs.iter())
                        .find(|(n, _)| n == name)
                        .map_or(String::new(), |(_, v)| v.clone())
                };
                (workflow, input("commit"), input("call"))
            }
            other => panic!("{other:?}"),
        })
        .collect()
}

/// How many runs of each workflow on each commit GitHub was asked for.
pub(super) fn counted(hub: &Hub) -> BTreeMap<(String, String), usize> {
    let mut counted = BTreeMap::new();
    for (workflow, commit, ..) in runs(hub) {
        *counted.entry((workflow, commit)).or_insert(0) += 1;
    }
    counted
}

/// The value a run of the hub's work is named by: of its round `asking`, on the commit, of the workflow, as `runs` says.
fn call_of(hub: &Hub, asking: Asking, commit: &str, runs: Runs, workflow: &str, named: Option<Named>) -> String {
    let given = hub.host.given();
    let request = Request {
        work: WORK,
        commit,
        asking,
        again: 0,
        runs,
        given: &given,
        lot_input: None,
        reads: None,
    };
    match named {
        Some(named) => hub.host.fast_call(request, workflow, &Selection::new(&named)),
        None => hub.host.call(request, workflow),
    }
}

// A lot of four whose last commit fails only by the lint, a check the fast workflow runs by name, which fails again there
// and passes on main's head: the full workflows run on the fourth commit alone, and each of the three commits before it
// runs only the lint by the fast workflow, under a call of the search's own, with the commit on a check branch of its own
// beside the run's as its run is asked for, and no branch left once it has its verdict. The third is found and said as
// that run found it. Fails where a step runs the full workflows or anything but the lint, runs under another work, round
// or call, shares a branch, or leaves one.
#[tokio::test]
async fn a_red_lot_whose_named_check_failed_is_searched_by_fast_runs_of_that_check_alone() {
    let hub = Hub::new().with(names_kind);
    let commits = four(&hub).await;
    hub.green(&commits[0]);
    hub.green(&commits[1]);
    fails(&hub, &commits[2]);
    fails(&hub, &commits[3]);
    let main = hub.main_on_github();
    let on_main = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &main, on_main, Some(("test-results", b_passed())));
    first_judged_first(&hub, &commits);
    let held = branches_at_dispatch(&hub);
    let asking = hub.round();
    let judged = lot_judged(&hub, &commits, asking).await;
    let lint = Part::Named {
        tests: Vec::new(),
        checks: vec!["lint".to_string()],
        new_tests: Vec::new(),
    };
    assert_eq!(judged.last.part.as_ref(), Some(&lint), "{judged:?}");
    let (at, red) = judged.red.clone().expect("a commit of the lot fails");
    assert_eq!(
        (at, judged.steps),
        (2, 3),
        "the third, the three before the last judged"
    );
    let failed = red.failed.expect("the third fails");
    let opening = format!(
        "On {} the check ran only what failed on the lot's last commit:\n\nThe fast workflow ran on the commit {}",
        commits[2], commits[2]
    );
    assert!(failed.starts_with(&opening), "{failed}");
    assert_eq!(red.part, Some(lint));
    // Where the project names the kind input, the runs of the search carry no kind, as no fast run does, and the full run
    // of the lot's last commit carries a formal check's.
    let fast_kinds = kinds_of(&hub, "fast.yml");
    assert!(
        !fast_kinds.is_empty() && fast_kinds.iter().all(Option::is_none),
        "{fast_kinds:?}"
    );
    assert_eq!(kinds_of(&hub, "ci.yml"), [Some("check".to_string())]);
    let ran: Vec<(String, String, String, String)> = runs(&hub);
    let lint_alone = "[\"lint\"]".to_string();
    let expected = [
        ("ci.yml", commits[3].as_str(), "", ""),
        (
            "fast.yml",
            commits[3].as_str(),
            "tools::tests::b\n",
            lint_alone.as_str(),
        ),
        ("fast.yml", main.as_str(), "", lint_alone.as_str()),
        ("fast.yml", commits[0].as_str(), "", lint_alone.as_str()),
        ("fast.yml", commits[1].as_str(), "", lint_alone.as_str()),
        ("fast.yml", commits[2].as_str(), "", lint_alone.as_str()),
    ];
    let expected: Vec<_> = (expected.iter())
        .map(|(w, c, t, k)| (w.to_string(), c.to_string(), t.to_string(), k.to_string()))
        .collect();
    // The steps go on together, so the order their runs are asked for in is not told.
    let sorted = |mut runs: Vec<(String, String, String, String)>| {
        runs[3..].sort_by_key(|(_, commit, ..)| commits.iter().position(|c| c == commit));
        runs
    };
    assert_eq!(
        sorted(ran),
        expected,
        "the full workflows on the fourth alone, then the lint alone"
    );
    let checking = check_branch(&branch(&hub.place()), asking);
    let held = held.lock().unwrap().clone();
    for ((workflow, commit, call), heads) in calls(&hub).into_iter().zip(held).skip(3) {
        assert_eq!(
            call,
            call_of(
                &hub,
                asking,
                &commit,
                Runs::Search,
                &workflow,
                Some(fast::named(&[], &["lint"]))
            ),
            "{commit}"
        );
        let place = commits.iter().position(|known| *known == commit).unwrap();
        let own = format!("{checking}-{place} {commit}");
        assert!(
            heads.lines().any(|line| line == own),
            "{own} as its run is asked for: {heads}"
        );
    }
    let left = run(&hub.github().bare, &["for-each-ref", "refs/heads/wf-check"]);
    assert_eq!(left, "", "no check branch is left");
}

// A change lint pass leaves the lot's search step unjudged when it needs the workspace lint result.
#[tokio::test]
async fn a_search_missing_the_failed_workspace_check_runs_the_full_workflow() {
    let workspace = "rust-workspace-lint";
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().unwrap().fast.checks.push(workspace.to_string());
    });
    let first = hub.committed().await;
    let tail = commit(&hub.place().dir, "two.txt", "Two.\n");
    let green = || Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("ci.yml", &tail, vec![check(workspace, red()), passed("test")], green());
    hub.github()
        .of_workflow("fast.yml", &tail, vec![check(workspace, red())], None);
    hub.github()
        .of_workflow("fast.yml", &hub.main_on_github(), vec![passed(workspace)], None);
    hub.github().of_workflow(
        "fast.yml",
        &first,
        vec![passed("lint"), check(workspace, Outcome::Skipped)],
        None,
    );
    hub.github()
        .of_workflow("ci.yml", &first, vec![passed(workspace), passed("test")], green());

    let judged = lot_judged(&hub, &[first.clone(), tail], hub.round()).await;
    assert_eq!(judged.red.map(|(at, _)| at), Some(1));
    let on_first: Vec<_> = runs(&hub)
        .into_iter()
        .filter(|(_, head, ..)| head == &first)
        .map(|(workflow, _, tests, checks)| (workflow, tests, checks))
        .collect();
    assert_eq!(
        on_first,
        [
            (
                "fast.yml".to_string(),
                String::new(),
                "[\"rust-workspace-lint\"]".to_string()
            ),
            ("ci.yml".to_string(), String::new(), String::new()),
        ]
    );
}

// A step of the search runs what failed by the fast workflow; without its machine the full workflow judges the commit
// in its place, and a note says why. Fails where the step is held, or judged without saying why.
#[tokio::test]
async fn a_search_step_whose_runner_the_installation_lacks_is_judged_by_the_full_workflow() {
    let hub = Hub::new().with(|config| {
        config.ci.as_mut().expect("a declaration").fast.runners = vec!["14900K".to_string()];
    });
    let head = hub.committed().await;
    let jobs = vec![passed("lint"), passed("test")];
    let junit = Some(("test-results", fast::junit_green()));
    hub.github().of_workflow("ci.yml", &head, jobs, junit);
    let main = hub.main_on_github();
    let given = hub.host.given();
    let request = Request {
        work: WORK,
        commit: &head,
        asking: hub.round(),
        again: 0,
        runs: Runs::Search,
        given: &given,
        lot_input: None,
        reads: None,
    };
    let part = Part::Named {
        tests: vec!["tools::tests::b".to_string()],
        checks: Vec::new(),
        new_tests: Vec::new(),
    };
    let judged = hub.host.judge_part(request, &main, &part, &Stop::never()).await;
    let verdict = judged.expect("checked").expect("nothing stopped it").verdict;
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    assert_eq!(runs(&hub).len(), 1, "the full workflow alone");
    let note = verdict.notes.first().expect("a note");
    assert!(note.contains("the workflow runs on 14900K"), "{note}");
}

// A lot of four whose last commit fails by the full workflow `slow.yml` alone, a job of it red with nothing of its own
// to explain it, red again when run again, and green on main's head: each commit before the last runs `slow.yml`
// alone, run again where it is red again, and never `ci.yml`, which passed. Fails where a step runs a workflow that did
// not fail the last commit, or where the step that passed has the runs it was judged by recorded on its commit, as the
// lot's last would, the project asking for it (`publish_runs`), or where a dispatch of a full workflow is sent a kind other
// than `check`, the project naming the kind input.
#[tokio::test]
async fn a_red_lot_whose_workflow_failed_unexplained_is_searched_by_that_workflow_alone() {
    let hub = Hub::new()
        .with(super::again::two_full)
        .with(super::record::publishing)
        .with(names_kind);
    let commits = four(&hub).await;
    let green = || Some(("test-results", fast::junit_green()));
    for commit in &commits {
        hub.github()
            .of_workflow("ci.yml", commit, vec![passed("lint"), passed("test")], green());
    }
    for commit in &commits[..2] {
        hub.github()
            .of_workflow("slow.yml", commit, vec![passed("proof")], green());
    }
    for commit in &commits[2..] {
        hub.github()
            .of_workflow("slow.yml", commit, vec![check("proof", red())], green());
    }
    let main = hub.main_on_github();
    hub.github()
        .of_workflow("slow.yml", &main, vec![passed("proof")], green());
    first_judged_first(&hub, &commits);
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    let slow = Part::Workflows(vec!["slow.yml".to_string()]);
    assert_eq!(judged.last.part.as_ref(), Some(&slow), "{judged:?}");
    let (at, red) = judged.red.clone().expect("a commit of the lot fails");
    assert_eq!(
        (at, judged.steps),
        (2, 3),
        "the third, the three before the last judged"
    );
    assert_eq!(red.part, Some(slow));
    let failed = red.failed.expect("the third fails");
    assert!(
        failed.starts_with(&format!(
            "On {} the check ran only what failed on the lot's last commit:",
            commits[2]
        )),
        "{failed}"
    );
    assert!(
        failed.contains(&format!("of `slow.yml` did not pass on the commit {}", commits[2])),
        "{failed}"
    );
    let key = |workflow: &str, commit: &str| (workflow.to_string(), commit.to_string());
    let expected = BTreeMap::from([
        (key("ci.yml", &commits[3]), 1),
        (key("slow.yml", &commits[3]), 2),
        (key("slow.yml", &main), 1),
        (key("slow.yml", &commits[0]), 1),
        (key("slow.yml", &commits[1]), 1),
        (key("slow.yml", &commits[2]), 2),
    ]);
    assert_eq!(counted(&hub), expected);
    assert_manifest_inputs(&hub, &commits);
    let asked = hub.dispatched().len();
    let next = lot_judged(&hub, &commits[..3], hub.round()).await;
    assert_eq!(next.red.map(|(at, _)| at), Some(2));
    let prefix: Vec<_> = manifest_inputs(&hub, "review_manifest")
        .into_iter()
        .skip(asked)
        .filter(|(_, commit, _)| *commit == commits[1])
        .collect();
    assert_eq!(prefix.len(), 1);
    assert_eq!(prefix[0].0, "slow.yml");
    assert_manifest_inputs(&hub, &commits);
    // The second commit passed `slow.yml` as a step of the search, and nothing was recorded for it or the failed last.
    let calls = hub.github().calls();
    assert!(hub.github().check_runs_made().is_empty(), "{calls:?}");
    assert!(
        !calls.contains(&"check_runs") && !calls.contains(&"create_check_run"),
        "{calls:?}"
    );
    // Where the project names the kind input, each dispatch of a full workflow in the search is sent the kind check.
    let slow_kinds = kinds_of(&hub, "slow.yml");
    assert!(
        !slow_kinds.is_empty() && slow_kinds.iter().all(|kind| kind.as_deref() == Some("check")),
        "{slow_kinds:?}"
    );
    let ci = kinds_of(&hub, "ci.yml");
    assert!(
        !ci.is_empty() && ci.iter().all(|kind| kind.as_deref() == Some("check")),
        "{ci:?}"
    );
}

// A lot of four whose last commit fails `tools::tests::b` again, which passes on main's head: the second commit has no
// test of that name, the run of the search building every unit, so it does not fail there, nor on the first, and the
// third, which fails it, is the one sent back. Fails where a test a commit does not have counts against it.
#[tokio::test]
async fn a_failing_test_a_commit_does_not_have_does_not_fail_it() {
    let hub = Hub::new();
    let commits = four(&hub).await;
    let red_by_b = || vec![passed("lint"), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &commits[3], red_by_b(), Some(("test-results", fast::junit())));
    for commit in &commits[2..] {
        hub.github()
            .of_workflow("fast.yml", commit, red_by_b(), Some(("test-results", fast::junit())));
    }
    for commit in &commits[..2] {
        hub.github().of_workflow(
            "fast.yml",
            commit,
            vec![passed("lint"), passed("test")],
            Some(("test-results", fast::junit_green())),
        );
    }
    let main = hub.main_on_github();
    hub.github().of_workflow(
        "fast.yml",
        &main,
        vec![passed("lint"), passed("test")],
        Some(("test-results", b_passed())),
    );
    first_judged_first(&hub, &commits);
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    let b = Part::Named {
        tests: vec!["tools::tests::b".to_string()],
        checks: Vec::new(),
        new_tests: Vec::new(),
    };
    assert_eq!(judged.last.part, Some(b), "{judged:?}");
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(2), "{judged:?}");
    assert_eq!(judged.steps, 3);
}

// A lot of two whose last commit fails `tools::tests::b` again and whose first passes it while a test the fast workflow
// ran beside it fails: the other test is no part of the step's verdict, which finds the first commit not failing and the
// last failing, as it does with nothing beside the test. Fails where a test nobody named judges a commit.
#[tokio::test]
async fn a_test_that_failed_beside_the_one_a_step_names_does_not_fail_the_commit() {
    let hub = Hub::new();
    let first = hub.committed().await;
    let commits = [first, commit(&hub.place().dir, "two.txt", "Two.\n")];
    let red_by_b = || vec![passed("lint"), check("test", red())];
    hub.github()
        .of_workflow("ci.yml", &commits[1], red_by_b(), Some(("test-results", fast::junit())));
    hub.github().of_workflow(
        "fast.yml",
        &commits[1],
        red_by_b(),
        Some(("test-results", fast::junit())),
    );
    let beside = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b" time="0.3"/></testsuite><testsuite name="repo_rules"><testcase name="silent::tests::beside" time="1"><failure message="boom">boom</failure></testcase></testsuite></testsuites>"#;
    hub.github().of_workflow(
        "fast.yml",
        &commits[0],
        vec![passed("lint"), check("test", red())],
        Some((
            "test-results",
            vec![("junit.xml".to_string(), beside.as_bytes().to_vec())],
        )),
    );
    let main = hub.main_on_github();
    hub.github().of_workflow(
        "fast.yml",
        &main,
        vec![passed("lint"), passed("test")],
        Some(("test-results", b_passed())),
    );
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(1), "{judged:?}");
    assert_eq!(judged.steps, 1, "{judged:?}");
}

/// A lot of two whose last commit fails `tools::tests::b` again, which passes on main's head, and whose first commit's
/// run of the search gives these results of the test: the step cannot judge it there, so the host judges that commit by
/// the whole check, within the one step. The full workflows run on it, under the round's own call and not the search's,
/// and their failure is the step's, with a note that says why.
async fn the_whole_check_judges_a_step_whose_run_gave(results: &str) {
    let hub = Hub::new();
    let first = hub.committed().await;
    let commits = [first, commit(&hub.place().dir, "two.txt", "Two.\n")];
    let red_by_b = || vec![passed("lint"), check("test", red())];
    for commit in &commits {
        hub.github()
            .of_workflow("ci.yml", commit, red_by_b(), Some(("test-results", fast::junit())));
    }
    hub.github().of_workflow(
        "fast.yml",
        &commits[1],
        red_by_b(),
        Some(("test-results", fast::junit())),
    );
    let cannot = vec![("test.xml".to_string(), results.as_bytes().to_vec())];
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &commits[0],
        vec![
            (vec![passed("lint"), passed("test")], Some(("test-results", cannot))),
            (red_by_b(), Some(("test-results", fast::junit()))),
        ],
    );
    let main = hub.main_on_github();
    hub.github().of_workflow(
        "fast.yml",
        &main,
        vec![passed("lint"), passed("test")],
        Some(("test-results", b_passed())),
    );
    let asking = hub.round();
    let judged = lot_judged(&hub, &commits, asking).await;
    let (at, red) = judged.red.clone().expect("a commit of the lot fails");
    assert_eq!((at, judged.steps), (0, 1), "one step, on the first");
    let failed = red.failed.expect("the first fails");
    assert!(
        failed.starts_with(&format!("The full workflows ran on the commit {}", commits[0])),
        "{failed}"
    );
    let note = format!(
        "What failed on the lot's last commit could not be judged on {} alone, so the full workflows judged that \
         commit:\n\nThe fast workflow ran on the commit {}",
        commits[0], commits[0]
    );
    assert!(
        red.notes.first().is_some_and(|said| said.starts_with(&note)),
        "{:?}",
        red.notes
    );
    let on_first: Vec<(String, String)> = (calls(&hub).into_iter())
        .filter(|(_, commit, _)| *commit == commits[0])
        .map(|(workflow, _, call)| (workflow, call))
        .collect();
    let call = |runs: Runs, workflow: &str, named| {
        (
            workflow.to_string(),
            call_of(&hub, asking, &commits[0], runs, workflow, named),
        )
    };
    // The search and the retry both name only the failed test, under separate calls.
    assert_eq!(
        on_first,
        [
            call(Runs::Search, "fast.yml", Some(fast::named(&["tools::tests::b"], &[]))),
            call(Runs::Own, "ci.yml", None),
            call(Runs::Own, "fast.yml", Some(fast::named(&["tools::tests::b"], &[])))
        ]
    );
    // What those runs were asked to run, read from the dispatches themselves and not from the call's own builder.
    let asked: Vec<(String, String, String)> = (runs(&hub).into_iter())
        .filter(|(_, commit, ..)| *commit == commits[0])
        .map(|(workflow, _, tests, checks)| (workflow, tests, checks))
        .collect();
    let b = "tools::tests::b\n".to_string();
    assert_eq!(
        asked,
        [
            ("fast.yml".to_string(), b.clone(), String::new()),
            ("ci.yml".to_string(), String::new(), String::new()),
            ("fast.yml".to_string(), b, String::new()),
        ]
    );
}

// Where the search's run on a step's commit skipped `tools::tests::b`, the step cannot judge it, and the whole check
// judges that commit. Fails where the search takes what it cannot judge for a pass or a failure, or where the whole
// check finds the search's run for its own.
#[tokio::test]
async fn what_the_search_cannot_judge_the_whole_check_judges() {
    let skipped = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><skipped/></testcase></testsuite></testsuites>"#;
    the_whole_check_judges_a_step_whose_run_gave(skipped).await;
}

// The second of two works breaks a test that the fast workflow will not run, and writes as skipped with why: the second
// is sent back with what the full workflows found, the first is not blamed, and no run of the search was given a budget.
// Under a second, a repository on disk and GitHub in memory; no other test holds a lot's blame where the fast workflow
// refuses the test.
#[tokio::test]
async fn a_lot_blames_the_work_that_breaks_a_test_the_fast_workflow_will_not_run() {
    let hub = Hub::new().with(super::fast::takes_budget_and_work);
    let first = hub.committed().await;
    let commits = [first, commit(&hub.place().dir, "two.txt", "Two.\n")];
    let jobs = || vec![passed("lint"), passed("test")];
    let refused = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::b"><skipped message="not run: a whole walk"/></testcase></testsuite></testsuites>"#;
    let refused = vec![("test.xml".to_string(), refused.as_bytes().to_vec())];
    (hub.github()).of_workflow("ci.yml", &commits[0], jobs(), Some(("test-results", b_passed())));
    let red_by_b = vec![passed("lint"), check("test", red())];
    (hub.github()).of_workflow("ci.yml", &commits[1], red_by_b, Some(("test-results", fast::junit())));
    for commit in &commits {
        (hub.github()).of_workflow("fast.yml", commit, jobs(), Some(("test-results", refused.clone())));
    }
    let main = hub.main_on_github();
    (hub.github()).of_workflow("ci.yml", &main, jobs(), Some(("test-results", b_passed())));
    (hub.github()).of_workflow("fast.yml", &main, jobs(), Some(("test-results", b_passed())));
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    let (at, red) = judged.red.clone().expect("a commit of the lot fails");
    assert_eq!(at, 1, "{red:?}");
    let failed = red.failed.expect("the second fails");
    assert!(
        failed.starts_with(&format!("The full workflows ran on the commit {}", commits[1])),
        "{failed}"
    );
    super::fast::assert_no_budget(&hub);
}

// Where the search's run on a step's commit did not build a unit that may hold `tools::tests::b`, the step cannot tell
// whether the commit has the test, and the whole check judges that commit. Fails where a test that may be in a unit not
// built is taken for one the commit does not have.
#[tokio::test]
async fn a_unit_the_search_did_not_build_has_the_whole_check_judge_its_commit() {
    let unbuilt = r#"<testsuites><testsuite name="carry"><testcase name="tools::tests::a"/></testsuite>
<testsuite name="db::rounds"><error message="build failed"/></testsuite></testsuites>"#;
    the_whole_check_judges_a_step_whose_run_gave(unbuilt).await;
}

// A test new to the project that took longer than the limit on the lot's last commit in all three of its runs there,
// and that does not on main's head, is found at the first commit of the lot that has it: the second has no test of its
// name, the third has it, and its work is the one sent back, told the test's times on the last commit and the limit,
// and that a later work may be what made it slow; it is not told that the test took too long on its own commit. Fails
// where the search judges the test's time on a step's commit, or misses the commit that added it.
#[tokio::test]
async fn a_too_slow_new_test_is_found_at_the_first_commit_it_runs_on() {
    let hub = Hub::limited();
    let commits = four(&hub).await;
    let a: Case = ("carry", "tools::tests::a", true, 10);
    let slow: Case = ("carry", SLOW, true, 300);
    full(&hub, &commits[3], &[a, slow]);
    fast_in_turn(&hub, &commits[3], &[&[slow], &[slow]]);
    let main = hub.main_on_github();
    fast_in_turn(&hub, &main, &[&[a]]);
    fast_in_turn(&hub, &commits[0], &[&[a]]);
    fast_in_turn(&hub, &commits[1], &[&[a]]);
    fast_in_turn(&hub, &commits[2], &[&[("carry", SLOW, true, 50)]]);
    first_judged_first(&hub, &commits);
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    let new_test = NewTest {
        unit: "carry".to_string(),
        name: SLOW.to_string(),
        millis: vec![300, 300, 300],
        limit: 200,
    };
    let expected = Part::Named {
        tests: Vec::new(),
        checks: Vec::new(),
        new_tests: vec![new_test],
    };
    assert_eq!(judged.last.part, Some(expected.clone()), "{judged:?}");
    let (at, red) = judged.red.clone().expect("a commit of the lot fails");
    assert_eq!(
        (at, judged.steps),
        (2, 3),
        "the third, the three before the last judged"
    );
    assert_eq!(red.part, Some(expected));
    let failed = red.failed.expect("the third fails");
    let said = format!(
        "The test `{SLOW}` is new to the project and took 0.3, 0.3, 0.3 seconds on the lot's last commit, over the 0.2 \
         seconds one test may take; {} is the first commit of the lot that has it. A later work of the lot may be what \
         made it slow: run it on {} and see its time.",
        commits[2], commits[2]
    );
    assert!(failed.ends_with(&said), "{failed}");
    assert!(!failed.contains("in the three runs of it the check made"), "{failed}");
}

/// A lot whose last commit has a new test of `carry` too slow, searched where the second commit's run of the search gives
/// these results and the third has the test: the commit found to have it.
async fn found_where_the_second_commit_ran(results: &str) -> (Hub, [String; 4], LotVerdict) {
    let hub = Hub::limited();
    let commits = four(&hub).await;
    let a: Case = ("carry", "tools::tests::a", true, 10);
    let slow: Case = ("carry", SLOW, true, 300);
    full(&hub, &commits[3], &[a, slow]);
    fast_in_turn(&hub, &commits[3], &[&[slow], &[slow]]);
    let main = hub.main_on_github();
    fast_in_turn(&hub, &main, &[&[a]]);
    fast_in_turn(&hub, &commits[0], &[&[a]]);
    let given = vec![("test.xml".to_string(), results.as_bytes().to_vec())];
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &commits[1],
        vec![(vec![passed("lint"), passed("test")], Some(("test-results", given)))],
    );
    full(&hub, &commits[1], &[a]);
    fast_in_turn(&hub, &commits[2], &[&[("carry", SLOW, true, 50)]]);
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    (hub, commits, judged)
}

// A search charges a new test to a commit by a test of its own unit and name, not by another unit's test of the name.
// Fails where a commit whose only test of the name is another unit's is taken to have the new one.
#[tokio::test]
async fn a_search_does_not_charge_a_new_test_to_a_commit_with_another_units_test_of_its_name() {
    let other = format!(
        r#"<testsuites><testsuite name="other"><testcase name="{SLOW}" time="0.010"/></testsuite></testsuites>"#
    );
    let (_, _, judged) = found_where_the_second_commit_ran(&other).await;
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(2), "{judged:?}");
}

// Where no test of the new one's unit and name ran and a unit was not built, the step cannot tell whether the commit has
// it, and the whole check judges that commit. Fails where the other unit's passing test of the name is taken for it.
#[tokio::test]
async fn a_search_cannot_say_a_commit_lacks_a_new_test_where_a_unit_was_not_built() {
    let unbuilt = format!(
        r#"<testsuites><testsuite name="other"><testcase name="{SLOW}" time="0.010"/></testsuite>
<testsuite name="carry"><error message="build failed"/></testsuite></testsuites>"#
    );
    let (hub, commits, judged) = found_where_the_second_commit_ran(&unbuilt).await;
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(2), "{judged:?}");
    assert!(
        (calls(&hub).iter()).any(|(workflow, commit, _)| workflow == "ci.yml" && *commit == commits[1]),
        "the whole check judges the second commit"
    );
}

// The search given again as the same round of the lot's last work, its runs having ended and the process that read
// main's head being a new one, finds every run it asked for by its call and asks for none: the step's run by name, and the whole check that step fell back to as it could not
// judge its commit. The verdict is the same. Fails where a step's run, or the whole check a step fell back to, is asked
// for twice.
#[tokio::test]
async fn a_search_tried_again_dispatches_nothing_new() {
    let hub = Hub::new().with(with_manifest);
    let first = hub.committed().await;
    let place = hub.place();
    let commits = [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
    ];
    fails(&hub, &commits[2]);
    let passes = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &commits[0], passes, Some(("test-results", b_passed())));
    // The second commit's run of the search has no job of the lint, so the full workflows judge it, and fail it, the
    // lint failing again. As it fails, the search needs the step on the first whichever of the two ends first.
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &commits[1],
        vec![
            (vec![passed("test")], None),
            (
                vec![check("lint", red()), passed("test")],
                Some(("test-results", b_passed())),
            ),
        ],
    );
    let full = vec![check("lint", red()), check("test", red())];
    (hub.github()).of_workflow("ci.yml", &commits[1], full, Some(("test-results", fast::junit())));
    let main = hub.main_on_github();
    let on_main = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &main, on_main, Some(("test-results", b_passed())));
    let asking = hub.round();
    let first = lot_judged(&hub, &commits, asking).await;
    let asked = hub.dispatched().len();
    assert_eq!(
        (first.red.as_ref().map(|(at, _)| *at), first.steps),
        (Some(1), 2),
        "{first:?}"
    );
    let on_second: Vec<String> = (calls(&hub).into_iter())
        .filter(|(_, commit, _)| *commit == commits[1])
        .map(|(workflow, ..)| workflow)
        .collect();
    assert_eq!(
        on_second,
        ["fast.yml", "ci.yml", "fast.yml"],
        "the search's run, then the whole check, which runs what failed again"
    );
    // A process that began again has read nothing of main's head.
    hub.host.flights.lock().unwrap().clear();
    let again = lot_judged(&hub, &commits, asking).await;
    assert_eq!(hub.dispatched().len(), asked, "nothing is asked for twice");
    assert_eq!(
        (again.red.map(|(at, red)| (at, red.failed)), again.steps),
        (first.red.map(|(at, red)| (at, red.failed)), first.steps)
    );
}

// The same prefix can need a different test on a later round of the check. Its old result only answers the old
// selection. The results contain exactly the test each run was set up to answer. Its third round tries the new
// selection again, which finds its run among the two the prefix's commit now has and asks for none. It is in the nightly
// group `lot-retries`: each judged commit pushes a branch, and its three rounds pass the limit for one test.
#[tokio::test]
async fn a_search_of_the_same_prefix_uses_the_tests_that_failed_the_new_tail() {
    let hub = Hub::new().with(with_manifest);
    let [first, second, old_tail, new_tail] = four(&hub).await;
    let main = hub.main_on_github();
    let a: Case = ("carry", "tools::tests::a", true, 10);
    let b: Case = ("carry", "tools::tests::b", true, 10);
    let red_a: Case = (a.0, a.1, false, a.3);
    let red_b: Case = (b.0, b.1, false, b.3);
    full(&hub, &old_tail, &[red_a]);
    full(&hub, &new_tail, &[red_b]);
    fast_in_turn(&hub, &old_tail, &[&[red_a]]);
    fast_in_turn(&hub, &new_tail, &[&[red_b]]);
    fast_in_turn(&hub, &second, &[&[a], &[red_b]]);
    fast_in_turn(&hub, &first, &[&[a], &[b]]);
    fast_in_turn(&hub, &main, &[&[a], &[b]]);

    hub.github().goes_on_until_deleted(&second, "-0");
    let run = RunId(1);
    let old = [first.clone(), second.clone(), old_tail];
    let new = [first, second.clone(), new_tail];
    let judged = lot_judged(&hub, &old, Asking::Round(run, 1)).await;
    assert_eq!(judged.red.map(|(at, _)| at), Some(2));
    let judged = lot_judged(&hub, &new, Asking::Round(run, 2)).await;
    let selected = |commit: &str| {
        runs(&hub)
            .into_iter()
            .filter(|(_, ran, _, _)| ran == commit)
            .map(|(_, _, tests, _)| tests)
            .collect::<Vec<_>>()
    };
    assert_eq!(selected(&second), ["tools::tests::a\n", "tools::tests::b\n"]);
    assert_eq!(selected(&main), ["tools::tests::a\n", "tools::tests::b\n"]);
    assert_eq!(judged.red.map(|(at, _)| at), Some(1));
    let asked = hub.dispatched().len();
    let judged = lot_judged(&hub, &new, Asking::Round(run, 3)).await;
    assert_eq!(judged.red.map(|(at, _)| at), Some(1));
    assert_eq!(hub.dispatched().len(), asked, "the same selection is reused");
    let prefix_calls: Vec<_> = calls(&hub)
        .into_iter()
        .filter(|(_, commit, _)| *commit == second)
        .collect();
    assert_ne!(prefix_calls[0].2, prefix_calls[1].2);
    let values: Vec<_> = manifest_inputs(&hub, "review_manifest")
        .into_iter()
        .filter(|(_, commit, _)| *commit == second)
        .map(|(_, _, value)| value.unwrap())
        .collect();
    assert_eq!(values[0], values[1]);
    assert!(
        manifest_inputs(&hub, "review_manifest")
            .into_iter()
            .filter(|(_, commit, _)| *commit == main)
            .all(|(_, _, value)| value.is_none())
    );
}

// A declaration refreshed as the tail begins must not change the inputs of a whole fallback in the same lot.
#[tokio::test]
async fn a_lot_uses_one_declaration_even_when_a_search_falls_back_to_the_whole_check() {
    let hub = Hub::new().with(with_manifest).with(|config| {
        config.ci.as_mut().unwrap().full.work_input = "original_work".to_string();
    });
    let [first, second, tail, next] = four(&hub).await;
    fails(&hub, &tail);
    let passes = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &first, passes, Some(("test-results", b_passed())));
    hub.github()
        .of_workflow_in_turn("fast.yml", &second, vec![(vec![passed("test")], None)]);
    let green = [("carry", "tools::tests::a", true, 10)];
    full(&hub, &second, &green);
    full(&hub, &next, &green);
    let main = hub.main_on_github();
    fast_in_turn(&hub, &main, &[&green]);
    let cell = hub.host.given_cell();
    hub.github().on_dispatch(move || {
        let mut given = (*cell.get()).clone();
        let ci = given.ci.as_mut().unwrap();
        ci.full.work_input = "changed_work".to_string();
        ci.lot_input = Some("next_manifest".to_string());
        cell.set(given);
    });

    let commits = [first, second.clone(), tail.clone()];
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    assert_eq!(judged.red.map(|(at, _)| at), Some(2));
    assert_manifest_inputs(&hub, &commits);
    assert!(
        manifest_inputs(&hub, "next_manifest")
            .iter()
            .all(|(_, _, value)| value.is_none())
    );
    let second_runs: Vec<_> = calls(&hub)
        .into_iter()
        .filter(|(_, id, _)| *id == second)
        .map(|(workflow, _, _)| workflow)
        .collect();
    assert_eq!(second_runs, ["fast.yml", "ci.yml"]);
    assert_eq!(hub.host.given().ci.as_ref().unwrap().full.work_input, "changed_work");
    let judged = lot_judged(&hub, std::slice::from_ref(&next), hub.round()).await;
    assert!(judged.red.is_none());
    let last = manifest_inputs(&hub, "next_manifest").pop().unwrap();
    let value: serde_json::Value = serde_json::from_str(last.2.as_ref().unwrap()).unwrap();
    assert_eq!(last.1, next);
    assert_eq!(value["manifest"]["tail"], next);
    assert_eq!(value["manifest"]["works"].as_array().unwrap().len(), 1);
    let seen: Vec<_> = hub
        .dispatched()
        .into_iter()
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. } if workflow == "ci.yml" => {
                let value = |want: &str| inputs.iter().find(|(name, _)| name == want).unwrap().1.clone();
                let input = inputs.iter().find(|(name, _)| name.ends_with("_work")).unwrap();
                Some((value("commit"), input.0.clone()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        seen,
        [
            (tail, "original_work".to_string()),
            (second, "original_work".to_string()),
            (next, "changed_work".to_string()),
        ]
    );
}

/// Two works of a lot, each with its pull request open at its head, and the commits the check made of them, the first on
/// main's head and the second on the first, each made ready to land: the places, the commits and what each ready gave.
async fn two_ready(hub: &Hub) -> ([Place; 2], [String; 2], [Ready; 2]) {
    hub.committed().await;
    let c1 = hub.landing().await;
    let second = hub.repo.place(SECOND);
    let started = crate::acts::start(
        &hub.repo.project,
        &hub.host,
        &second_branch(&second),
        &Mutex::new(()),
        &crate::held::Stop::never(),
    )
    .await;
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

/// The work's three commits, each made on the one before it on the work's branch, the last failing by its lint
/// ([`fails`]), which passes on main's head with `tools::tests::b`.
async fn three_failing(hub: &Hub) -> [String; 3] {
    let first = hub.committed().await;
    let place = hub.place();
    let commits = [
        first,
        commit(&place.dir, "two.txt", "Two.\n"),
        commit(&place.dir, "three.txt", "Three.\n"),
    ];
    fails(hub, &commits[2]);
    let passes = vec![passed("lint"), passed("test")];
    let main = hub.main_on_github();
    (hub.github()).of_workflow("fast.yml", &main, passes, Some(("test-results", b_passed())));
    commits
}

// A round told to stop while both steps of the search are under way gives no verdict and leaves each step's branch,
// which the work's end finds with its other check branches; the round given again waits for the runs asked for, asks for
// none, and leaves no branch. Fails where the steps do not go on together, a stopped step is read as a verdict, the
// branches left are not found, or a run is asked for twice.
#[tokio::test]
async fn a_search_stopped_with_its_steps_under_way_asks_for_nothing_again_when_tried_again() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    let passes = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &commits[0], passes, Some(("test-results", b_passed())));
    (hub.github()).of_workflow("fast.yml", &commits[1], vec![check("lint", red())], None);
    // The last commit's two runs and main's end as they are asked for; the steps' go on.
    hub.github().runs_go_on_after(3);
    let run = RunId(1);
    let place = hub.place();
    let main = hub.main_on_github();
    let entries = entries_for(&commits);
    let branch = branch(&place);
    let repository = Mutex::new(());
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let asking = (Asking::Round(run, 1), &repository);
    let search = crate::host::lot_verdict(&*hub.host, &branch, &entries, &main, asking, &mut stop);
    let stop_both = async {
        while hub.dispatched().len() < 5 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        tell.send(true).expect("the search listens");
    };
    let both = async { tokio::join!(search, stop_both) };
    let (found, ()) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("both steps are asked for, and the stop ends the round");
    assert!(matches!(found, Ok(None)), "{found:?}");
    assert_eq!(
        cancelled(&hub),
        Vec::<u64>::new(),
        "the round tried again reads the runs"
    );
    let checking = check_branch(&branch, Asking::Round(run, 1));
    let left = [format!("{checking}-0"), format!("{checking}-1")];
    assert_eq!(hub.checks(), left);
    assert_eq!(hub.host.trials(&branch).await.expect("listed"), left);

    hub.github().finish_runs();
    let again = lot_judged(&hub, &commits, Asking::Round(run, 2)).await;
    assert_eq!(again.red.map(|(at, _)| at), Some(1));
    assert_eq!(hub.dispatched().len(), 5, "nothing is asked for twice");
    assert_eq!(hub.checks(), Vec::<String>::new());
}

// The first commit's step fails while the second's goes on: the first is named without waiting for it, its run is
// cancelled and no other, and its branch is deleted. The round given again, which finds that run cancelled, names the
// same commit without waiting for the step, and leaves no run of it going on. Fails where the search waits for the step,
// a run it needs or one that ended is cancelled, or the round tried again waits for a run no step needs.
#[tokio::test]
async fn a_search_settled_early_cancels_the_runs_of_the_steps_it_has_no_need_of() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    (hub.github()).of_workflow("fast.yml", &commits[0], vec![check("lint", red())], None);
    let passes = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &commits[1], passes, Some(("test-results", b_passed())));
    // The last commit's two runs and main's end as they are asked for; the steps' go on.
    hub.github().runs_go_on_after(3);
    let run = RunId(1);
    let search = lot_judged(&hub, &commits, Asking::Round(run, 1));
    let end_first = async {
        dispatches(&hub, 5).await;
        let second = hub.github().going_on(&commits[1]);
        hub.github().finish_commit(&commits[0]);
        second
    };
    let both = async { tokio::join!(search, end_first) };
    let (found, second) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the search does not wait for the second commit's step");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(second.len(), 1);
    assert_eq!(cancelled(&hub), second);
    assert_eq!(hub.checks(), Vec::<String>::new());

    let again = lot_judged(&hub, &commits, Asking::Round(run, 2));
    let again = tokio::time::timeout(Duration::from_secs(5), again)
        .await
        .expect("the round tried again waits for no run of the second commit");
    assert_eq!(again.red.map(|(at, _)| at), Some(0));
    assert_eq!(hub.github().going_on(&commits[1]), Vec::<u64>::new());
    assert_eq!(hub.checks(), Vec::<String>::new());
}

/// Waits until GitHub has made `runs` runs: a run asked for is listed only once the request for it is answered.
pub(super) async fn dispatches(hub: &Hub, runs: usize) {
    while hub.github().runs_made() < runs {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// Waits until a run is under way on each of these commits.
pub(super) async fn under_way(hub: &Hub, commits: &[&str]) {
    while (commits.iter()).any(|commit| hub.github().going_on(commit).is_empty()) {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
}

/// Gives the second commit of [`three_failing`] a run of the search with no job of the lint, so that the full workflows
/// judge it, and has the first commit fail by its lint.
fn second_needs_the_full_workflows(hub: &Hub, commits: &[String]) {
    (hub.github()).of_workflow("fast.yml", &commits[0], vec![check("lint", red())], None);
    hub.github().of_workflow_in_turn(
        "fast.yml",
        &commits[1],
        vec![
            (vec![passed("test")], None),
            (
                vec![check("lint", red()), check("test", red())],
                Some(("test-results", fast::junit())),
            ),
        ],
    );
    let full = vec![check("lint", red()), check("test", red())];
    (hub.github()).of_workflow("ci.yml", &commits[1], full, Some(("test-results", fast::junit())));
}

// The step the search has no need of is reading main's head for a test it found failing when the first commit fails:
// that reading is cancelled too, and nothing of it is left going on, after the round given again either. Fails where the
// runs a stopped step asked for on main's head are left to run (docs/installing.md: the runs of the other steps are
// cancelled).
#[tokio::test]
async fn a_search_settled_early_cancels_a_stopped_steps_reading_of_mains_head() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    second_needs_the_full_workflows(&hub, &commits);
    let main = hub.main_on_github();
    hub.github().goes_on_from("fast.yml", &commits[0], 0);
    // The second run of the fast workflow on main's head is the second step's reading of it, the first the last commit's.
    hub.github().goes_on_from("fast.yml", &main, 1);
    let run = RunId(1);
    let search = lot_judged(&hub, &commits, Asking::Round(run, 1));
    let end_first = async {
        under_way(&hub, &[&commits[0], &main]).await;
        let reading = hub.github().going_on(&main);
        hub.github().finish_commit(&commits[0]);
        reading
    };
    let both = async { tokio::join!(search, end_first) };
    let (found, reading) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the search does not wait for the reading of main");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(reading.len(), 1);
    assert_eq!(cancelled(&hub), reading);
    assert_eq!(hub.checks(), Vec::<String>::new());

    let again = lot_judged(&hub, &commits, Asking::Round(run, 2));
    let again = tokio::time::timeout(Duration::from_secs(5), again)
        .await
        .expect("the round tried again waits for no reading of main");
    assert_eq!(again.red.map(|(at, _)| at), Some(0));
    assert_eq!(hub.github().going_on(&main), Vec::<u64>::new());
}

// A run of the step the search has no need of was cancelled on GitHub before the search was settled, and the step went
// on to the full workflows. The verdict follows at once: there is nothing to wait for of a run that is already listed as
// cancelled. Fails where the cancel of the step's runs waits out the time a run takes to be listed for it.
#[tokio::test]
async fn a_search_settled_early_does_not_wait_for_a_run_that_was_cancelled_before() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    second_needs_the_full_workflows(&hub, &commits);
    hub.github().runs_go_on_after(3);
    let run = RunId(1);
    let search = lot_judged(&hub, &commits, Asking::Round(run, 1));
    let end_first = async {
        dispatches(&hub, 5).await;
        hub.github().cancel_commit(&commits[1]);
        dispatches(&hub, 6).await;
        hub.github().finish_commit(&commits[0]);
    };
    let both = async { tokio::join!(search, end_first) };
    let (found, ()) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the search does not wait for a run that is already cancelled");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(hub.github().going_on(&commits[1]), Vec::<u64>::new());
}

// A look at the run of a step fails, which ends that step, and the search is then settled without it: its run, which
// nothing reads, is cancelled with the runs of the other steps the search has no need of, and its branch deleted
// (docs/installing.md: the runs of the other steps are then cancelled and their branches deleted). Fails where the run
// of the failed step is left to run.
#[tokio::test]
async fn a_search_settled_without_a_step_a_fault_ended_cancels_that_steps_run() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    second_needs_the_full_workflows(&hub, &commits);
    hub.github().goes_on_from("fast.yml", &commits[0], 0);
    // The second step's run of the full workflow goes on.
    hub.github().goes_on_from("ci.yml", &commits[1], 0);
    // Through the wrappers an act reaches the host by, each of which has to pass on what the search asks of the host.
    let (to, _said) = tokio::sync::mpsc::unbounded_channel();
    let host = Answering::new(hub.host.clone(), service::RoundReply::new(WORK, RunId(1), to).teller());
    let (entries, place, main) = (entries_for(&commits), hub.place(), hub.main_on_github());
    let (branch, repository, mut stop) = (branch(&place), Mutex::new(()), Stop::never());
    let asking = (hub.round(), &repository);
    let search = crate::host::lot_verdict(&host, &branch, &entries, &main, asking, &mut stop);
    let end_first = async {
        under_way(&hub, &[&commits[0], &commits[1]]).await;
        let full = hub.github().going_on(&commits[1]);
        hub.github().refuse_runs_once("ci.yml", "GitHub did not answer");
        // The next look at the full workflow is the second step's, which the refusal ends.
        while hub.github().refusal_pending() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        hub.github().finish_commit(&commits[0]);
        full
    };
    let both = async { tokio::join!(search, end_first) };
    let (found, full) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the search does not wait for the second commit's step");
    let found = found.expect("judged").expect("not stopped");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(full.len(), 1);
    assert_eq!(cancelled(&hub), full);
    assert_eq!(hub.checks(), Vec::<String>::new());
}

// The step the search has no need of has just asked for a run GitHub does not list yet when the first commit fails: the
// cancel waits for the run to be listed and cancels it. Fails where a run not listed yet is left to run.
#[tokio::test]
async fn a_search_settled_early_cancels_a_run_github_does_not_list_yet() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    second_needs_the_full_workflows(&hub, &commits);
    hub.github().goes_on_from("fast.yml", &commits[0], 0);
    hub.github().goes_on_from("fast.yml", &commits[1], 0);
    hub.github().goes_on_from("ci.yml", &commits[1], 0);
    let search = lot_judged(&hub, &commits, hub.round());
    let end_first = async {
        under_way(&hub, &[&commits[0], &commits[1]]).await;
        hub.github().hide_later_runs();
        hub.github().finish_commit(&commits[1]);
        under_way(&hub, &[&commits[1]]).await;
        let full = hub.github().going_on(&commits[1]);
        hub.github().finish_commit(&commits[0]);
        // Long against the millisecond between two looks, so that the cancel has looked before the run is listed.
        tokio::time::sleep(Duration::from_millis(100)).await;
        hub.github().lists_runs();
        full
    };
    let both = async { tokio::join!(search, end_first) };
    let (found, full) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("the search waits only until the run is listed");
    assert_eq!(found.red.map(|(at, _)| at), Some(0));
    assert_eq!(full.len(), 1);
    assert_eq!(cancelled(&hub), full);
    assert_eq!(hub.github().going_on(&commits[1]), Vec::<u64>::new());
}

// One step's run is refused while the other step ends: the round fails with that refusal, and the round given again
// reads the ended step's run and the last commit's, and asks only for what the refused step still lacks. Fails where the
// ended step is asked for again, or the refused one is taken as judged.
#[tokio::test]
async fn a_search_with_one_step_refused_asks_only_for_that_step_when_tried_again() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    let passes = vec![passed("lint"), passed("test")];
    (hub.github()).of_workflow("fast.yml", &commits[0], passes, Some(("test-results", b_passed())));
    // The second commit's first run has no job of the lint, so the full workflows judge it.
    let lint_red = vec![check("lint", red())];
    (hub.github()).of_workflow_in_turn(
        "fast.yml",
        &commits[1],
        vec![(vec![passed("test")], None), (lint_red, None)],
    );
    let full = vec![check("lint", red()), passed("test")];
    (hub.github()).of_workflow("ci.yml", &commits[1], full, Some(("test-results", fast::junit_green())));
    // The last commit's run of the full workflows is asked for first, and every later one is refused.
    let host = hub.host.clone();
    (hub.github()).on_dispatch(move || host.api.refuse_dispatch_of("ci.yml", "HTTP 500: no"));
    let run = RunId(1);
    let failed = judge_entries(&hub, &entries_for(&commits), Asking::Round(run, 1)).await;
    assert!(failed.is_err(), "{failed:?}");
    let asked = runs(&hub).len();
    let of_first = runs(&hub).iter().filter(|asked| asked.1 == commits[0]).count();
    assert_eq!(of_first, 1, "the first commit's step ended beside the refused one");

    hub.github().on_dispatch(|| {});
    hub.github().allow_dispatch_of("ci.yml");
    let again = lot_judged(&hub, &commits, Asking::Round(run, 2)).await;
    assert_eq!(again.red.map(|(at, _)| at), Some(1));
    let new: Vec<_> = (runs(&hub).split_off(asked).into_iter())
        .map(|(workflow, commit, ..)| (workflow, commit))
        .collect();
    let second = |workflow: &str| (workflow.to_string(), commits[1].clone());
    assert_eq!(new, [second("ci.yml"), second("fast.yml")]);
}

// Each earlier commit's step falls back to the full workflows and fails `tools::tests::b`, which the last commit did not:
// whether it is main's is read on main's head once for them all, though they go on together. Fails where each step asks
// for its own run on main's head, or a step's red is not the change's.
#[tokio::test]
async fn steps_that_need_the_same_reading_of_main_ask_for_it_once() {
    let hub = Hub::new();
    let commits = three_failing(&hub).await;
    for commit in &commits[..2] {
        (hub.github()).of_workflow_in_turn(
            "fast.yml",
            commit,
            vec![
                (vec![passed("test")], None),
                (vec![check("test", red())], Some(("test-results", fast::junit()))),
            ],
        );
        let full = vec![passed("lint"), check("test", red())];
        (hub.github()).of_workflow("ci.yml", commit, full, Some(("test-results", fast::junit())));
    }
    let judged = lot_judged(&hub, &commits, hub.round()).await;
    assert_eq!(judged.red.map(|(at, _)| at), Some(0));
    let main = hub.main_on_github();
    let on_main: Vec<_> = (runs(&hub).into_iter())
        .filter(|(_, commit, ..)| *commit == main)
        .map(|(_, _, tests, checks)| (tests, checks))
        .collect();
    let lint = (String::new(), r#"["lint"]"#.to_string());
    let b = ("tools::tests::b\n".to_string(), String::new());
    assert_eq!(on_main, [lint, b]);
}

/// A check that ran to a conclusion in this many seconds, created when its run was.
fn lasting(name: &str, outcome: Outcome, seconds: u64) -> Check {
    Check {
        took: Some(seconds),
        queued: Some(0),
        created: Some(1_000),
        ..check(name, outcome)
    }
}

/// The verdict of the host on the last commit of the first two of `commits`, the works before a lot's first failing one,
/// asked for by the second work's round, the search's runs being those of the hub's work.
async fn completed(
    hub: &Hub,
    commits: &[String],
    last: &Verdict,
    before: &Verdict,
    searched: Asking,
    stop: &mut Stop,
) -> Completion {
    completed_by(hub, commits, last, before, searched, hub.round(), stop).await
}

/// [`completed`], asked for by the round `asking`.
async fn completed_by(
    hub: &Hub,
    commits: &[String],
    last: &Verdict,
    before: &Verdict,
    searched: Asking,
    asking: Asking,
    stop: &mut Stop,
) -> Completion {
    let entries = entries_for(&commits[..2]);
    let (place, main) = (hub.place(), hub.main_on_github());
    let found = Found {
        last,
        before,
        searched: (WORK, searched),
    };
    (hub.host)
        .complete(
            &second_branch(&place),
            Manifest::new(&main, &entries).expect("a lot of two"),
            &hub.host.check_settings(),
            found,
            asking,
            &Mutex::new(()),
            stop,
        )
        .await
        .expect("the host answers")
}

// The search failed the lot's last commit by `slow.yml`, and `ci.yml` came to no result there, as one cancelled: the
// works before are judged where what `ci.yml` usually takes, with nothing known of what it had run, is less than what
// `slow.yml` took on the step. Fails where the cancelled workflow is taken as never shorter.
#[tokio::test]
async fn a_workflow_with_no_result_is_taken_for_its_usual_time() {
    let hub = Hub::new().with(super::again::two_full);
    let commits = four(&hub).await;
    for workflow in ["ci.yml", "slow.yml"] {
        let green = Some(("test-results", fast::junit_green()));
        hub.github()
            .of_workflow(workflow, &commits[1], vec![passed("lint"), passed("test")], green);
    }
    let last = took(&[("slow.yml", 600_000)], slow_part());
    let before = took(&[("slow.yml", 600_000)], None);
    let mut stop = usually(Some(60_000));
    let completion = completed(&hub, &commits, &last, &before, hub.round(), &mut stop).await;
    assert!(matches!(completion, Completion::Judged(_)), "{completion:?}");
}

// Where `ci.yml` came to no result, the works before are not judged where what it usually takes, or what a run of it had
// run there, is not less than what `slow.yml` took on the step, or where it has no usual time: nothing is asked of GitHub.
// Fails where a workflow that had run longer is taken for its usual time, or one with no usual time for a short one.
#[tokio::test]
async fn a_workflow_with_no_result_that_may_take_as_long_leaves_the_works_before_unchecked() {
    let hub = Hub::new().with(super::again::two_full);
    let commits = four(&hub).await;
    let before = took(&[("slow.yml", 600_000)], None);
    let cases = [
        (Some(600_000), Some(1_000)),
        (Some(60_000), Some(600_000)),
        (None, Some(1_000)),
    ];
    for (usual, ran) in cases {
        let mut last = took(&[("slow.yml", 600_000)], slow_part());
        last.ran_at_least = ran.iter().map(|ran| ("ci.yml".to_string(), *ran)).collect();
        let completion = completed(&hub, &commits, &last, &before, hub.round(), &mut usually(usual)).await;
        assert_eq!(completion, Completion::Unrun, "usual {usual:?}, ran {ran:?}");
    }
    assert!(hub.dispatched().is_empty(), "{:?}", hub.dispatched());
}

/// A stop that tells the host what `ci.yml` usually takes, in milliseconds, where it has a usual time.
fn usually(millis: Option<u64>) -> Stop {
    let times = millis.iter().map(|millis| ("ci.yml".to_string(), *millis)).collect();
    Stop::never().workflow_times(std::sync::Arc::new(times))
}

/// A verdict whose full workflows took these milliseconds, failed by the part where one is given.
fn took(times: &[(&str, u64)], part: Option<Part>) -> Verdict {
    Verdict {
        failed: part.as_ref().map(|_| "the commit fails".to_string()),
        part,
        took: times.iter().map(|(name, millis)| (name.to_string(), *millis)).collect(),
        ..Verdict::default()
    }
}

fn slow_part() -> Option<Part> {
    Some(Part::Workflows(vec!["slow.yml".to_string()]))
}

#[tokio::test]
async fn formal_completion_uses_the_matching_early_first_and_full_runs() {
    formal_completion_after_early_runs(InputChange::None, false, EarlyDispatch::Accepted).await;
}

#[tokio::test]
async fn changing_only_kind_rejects_the_early_full_run_during_live_completion() {
    formal_completion_after_early_runs(InputChange::FullKind, false, EarlyDispatch::Accepted).await;
}

#[tokio::test]
async fn changing_only_kind_rejects_the_early_full_run_after_restart() {
    formal_completion_after_early_runs(InputChange::FullKind, true, EarlyDispatch::Accepted).await;
}

#[tokio::test]
async fn changing_the_fast_work_input_rejects_the_early_first_checks() {
    formal_completion_after_early_runs(InputChange::FastWork, true, EarlyDispatch::Accepted).await;
}

// The installation guide requires the formal check to match every dispatch input before reusing an early run.
#[tokio::test]
async fn changing_the_test_stop_rejects_the_early_full_run_after_restart() {
    formal_completion_after_early_runs(InputChange::FullStop, true, EarlyDispatch::Accepted).await;
}

#[tokio::test]
async fn changing_the_test_stop_rejects_the_early_first_checks_during_live_completion() {
    formal_completion_after_early_runs(InputChange::FastStop, false, EarlyDispatch::Accepted).await;
}

// Decision the-engine-places-each-run-on-a-machine-its-workflow-may-run-on applies when formal completion adopts a run.
#[tokio::test]
async fn removing_the_recorded_runner_rejects_the_early_full_run_after_restart() {
    formal_completion_after_early_runs(InputChange::FullRunner, true, EarlyDispatch::Accepted).await;
}

#[tokio::test]
async fn formal_completion_dispatches_normally_after_a_definite_early_refusal() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Refused).await;
}

#[tokio::test]
async fn formal_completion_refuses_an_unconfirmed_early_intent_without_dispatching_again() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Unlisted).await;
}

#[tokio::test]
async fn formal_completion_uses_ordinary_calls_after_confirmed_early_runs_are_cancelled() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Cancelled).await;
}

#[tokio::test]
async fn formal_completion_does_not_accept_an_external_rerun_of_an_early_check() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::ExternalRerun).await;
}

#[tokio::test]
async fn formal_completion_uses_the_adopted_receipt_even_if_the_listing_fails() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::FailedListing).await;
}

#[tokio::test]
async fn cancellation_after_the_opening_listing_uses_an_ordinary_call_in_the_same_round() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::CancelledDuringRead).await;
}

#[tokio::test]
async fn external_attempt_before_an_early_job_rerun_requires_an_ordinary_run() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::BeforeJobRerun).await;
}

#[tokio::test]
async fn external_attempt_after_an_early_job_rerun_requires_an_ordinary_run() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::AfterJobRerun).await;
}

#[tokio::test]
async fn formal_job_rerun_of_an_early_run_uses_its_expected_attempt() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::FormalJobRerun).await;
}

#[tokio::test]
async fn a_refused_formal_job_rerun_of_an_early_run_does_not_dispatch_the_workflow_again() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::RefusedFormalJobRerun).await;
}

#[tokio::test]
async fn an_external_attempt_with_only_a_saved_intent_holds_after_restart() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::UnconfirmedJobRerun).await;
}

#[tokio::test]
async fn a_saved_rerun_receipt_waits_past_the_old_attempt_after_restart() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::RecoveredJobRerun).await;
}

#[tokio::test]
async fn a_cancelled_rerun_seen_at_restart_uses_an_ordinary_call() {
    formal_completion_after_early_runs(
        InputChange::None,
        true,
        EarlyDispatch::CancelledJobRerun { delayed: false },
    )
    .await;
}

#[tokio::test]
async fn a_cancelled_rerun_seen_during_recovery_uses_an_ordinary_call() {
    formal_completion_after_early_runs(
        InputChange::None,
        true,
        EarlyDispatch::CancelledJobRerun { delayed: true },
    )
    .await;
}

#[tokio::test]
async fn formal_completion_recovers_the_unique_early_run_without_a_receipt() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Dated(Discovery::Unique)).await;
}

#[tokio::test]
async fn formal_completion_rejects_ambiguous_early_runs_without_a_receipt() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Dated(Discovery::Ambiguous)).await;
}

#[tokio::test]
async fn formal_completion_rejects_an_incomplete_listing_for_an_early_intent() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::Dated(Discovery::Incomplete)).await;
}

#[tokio::test]
async fn an_acknowledged_prefix_intent_without_an_http_send_consumes_the_choice_after_restart() {
    formal_completion_after_early_runs(InputChange::None, true, EarlyDispatch::CrashAfterIntent).await;
}

#[tokio::test]
async fn formal_completion_can_decline_an_already_started_prefix() {
    formal_completion_after_early_runs(InputChange::None, false, EarlyDispatch::TooLong).await;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputChange {
    None,
    FullKind,
    FastWork,
    FullStop,
    FastStop,
    FullRunner,
}

impl InputChange {
    fn fast(self) -> bool {
        matches!(self, Self::FastWork | Self::FastStop)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EarlyDispatch {
    Accepted,
    Refused,
    Unlisted,
    Dated(Discovery),
    CrashAfterIntent,
    TooLong,
    Cancelled,
    CancelledDuringRead,
    ExternalRerun,
    BeforeJobRerun,
    AfterJobRerun,
    FormalJobRerun,
    RefusedFormalJobRerun,
    UnconfirmedJobRerun,
    RecoveredJobRerun,
    CancelledJobRerun { delayed: bool },
    FailedListing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Discovery {
    Unique,
    Ambiguous,
    Incomplete,
}

impl EarlyDispatch {
    fn replaces(self) -> bool {
        matches!(
            self,
            Self::Refused
                | Self::Cancelled
                | Self::CancelledDuringRead
                | Self::ExternalRerun
                | Self::BeforeJobRerun
                | Self::AfterJobRerun
                | Self::CancelledJobRerun { .. }
        )
    }
}

async fn formal_completion_after_early_runs(change: InputChange, restart: bool, early: EarlyDispatch) {
    use crate::host::prefix::Checks;
    use work::CheckCiOperation;

    use crate::host::github::fake::CLOCK_START;
    use std::sync::atomic::{AtomicU64, Ordering};
    struct DiscoveryClock(AtomicU64);
    impl service::Clock for DiscoveryClock {
        fn now(&self) -> Result<work::Time, String> {
            Ok(work::Time(self.0.load(Ordering::Relaxed)))
        }
    }

    let dated = matches!(early, EarlyDispatch::Dated(_));
    let clock = Arc::new(DiscoveryClock(AtomicU64::new(CLOCK_START)));
    let original_limit = Duration::from_secs(30);
    let restarted_now = CLOCK_START + 120_000;
    let hub = Hub::new()
        .with(with_manifest)
        .with(super::again::two_full)
        .with(|config| {
            if dated {
                config.start = original_limit;
                config.machines = Arc::new(super::super::machines::Machines::new(clock.clone()));
            } else if early == EarlyDispatch::Unlisted {
                config.start = Duration::from_millis(80);
            }
            let ci = config.ci.as_mut().unwrap();
            if change == InputChange::FastStop {
                ci.full.test_stop_input.clear();
            } else if change == InputChange::FullStop {
                ci.fast.test_stop_input.clear();
            }
            if change == InputChange::FullRunner {
                config.runners.push("nuc".into());
            }
            let full = &mut ci.full;
            full.earlier_commits = vec!["slow.yml".to_owned()];
            full.first_checks = vec!["lint".to_owned()];
        });
    if change == InputChange::FullRunner {
        hub.github().lists_runners(
            Ok(vec![super::loads::runner("small-1", true, Some(false), "nuc")]),
            None,
        );
    }
    let job_rerun = matches!(
        early,
        EarlyDispatch::BeforeJobRerun
            | EarlyDispatch::AfterJobRerun
            | EarlyDispatch::FormalJobRerun
            | EarlyDispatch::RefusedFormalJobRerun
            | EarlyDispatch::UnconfirmedJobRerun
            | EarlyDispatch::RecoveredJobRerun
            | EarlyDispatch::CancelledJobRerun { .. }
    );
    if matches!(
        early,
        EarlyDispatch::BeforeJobRerun
            | EarlyDispatch::AfterJobRerun
            | EarlyDispatch::FormalJobRerun
            | EarlyDispatch::RefusedFormalJobRerun
    ) {
        hub.with_workflow(super::red::CI);
    }
    let first = hub.committed().await;
    let commits = [first, commit(&hub.place().dir, "two.txt", "Two.\n")];
    let main = hub.main_on_github();
    let place = hub.place();
    let branch = second_branch(&place);
    let entries = entries_for(&commits[..2]);
    let manifest = Manifest::new(&main, &entries).unwrap();
    let asking = Asking::Round(RunId(3), 1);
    let searched = Asking::Round(RunId(9), 1);
    let original = hub.host.given();
    let lot_input = LotInput::new("review_manifest", manifest).unwrap();
    let original_request = Request {
        work: SECOND,
        commit: &commits[1],
        asking,
        again: 0,
        runs: Runs::Own,
        given: &original,
        lot_input: Some(&lot_input),
        reads: None,
    };
    let lot = work::PrefixCompletion {
        tail_work: WORK.0,
        tail_run: RunId(9),
        works: vec![1, 2, 3, 4],
    };
    let monitor = std::sync::Arc::new(Checks::default());
    monitor.open(lot.clone());
    monitor.expect(
        BTreeMap::from([("slow.yml".to_string(), vec!["search".into()])]),
        Vec::new(),
    );
    if early == EarlyDispatch::Unlisted {
        hub.github().hide_runs();
    } else if !matches!(early, EarlyDispatch::Dated(_)) {
        hub.github().return_dispatch_details();
    }
    if early == EarlyDispatch::Refused {
        hub.github().refuse_dispatch_of("ci.yml", "HTTP 422: no permission");
        hub.github().refuse_dispatch_of("fast.yml", "HTTP 422: no permission");
    }
    if early == EarlyDispatch::ExternalRerun {
        for workflow in ["ci.yml", "fast.yml"] {
            hub.github().attempt_of(workflow, 0, Some(2));
        }
    }

    let green = || Some(("test-results", fast::junit_green()));
    hub.github()
        .of_workflow("slow.yml", &commits[1], vec![passed("proof")], green());
    hub.github()
        .of_workflow("ci.yml", &main, vec![passed("lint"), passed("test")], green());
    hub.green(&commits[1]);
    hub.green(&main);
    let sum = check("check", red());
    let sum_id = sum.id;
    if job_rerun {
        let passing = || vec![passed("lint"), passed("test"), passed("check")];
        hub.github().of_workflow_in_turn(
            "ci.yml",
            &commits[1],
            vec![
                (vec![passed("lint"), passed("test"), sum], green()),
                (passing(), green()),
            ],
        );
        hub.github()
            .after_rerun("ci.yml", &commits[1], vec![(passing(), green())]);
    }
    if matches!(
        change,
        InputChange::FullKind | InputChange::FullStop | InputChange::FullRunner
    ) {
        hub.github().of_workflow_in_turn(
            "ci.yml",
            &commits[1],
            vec![
                (vec![passed("lint"), passed("test")], green()),
                (vec![passed("lint"), check("test", red())], green()),
            ],
        );
    }
    if change.fast() {
        hub.github().of_workflow_in_turn(
            "fast.yml",
            &commits[1],
            vec![(vec![passed("lint")], green()), (vec![check("lint", red())], green())],
        );
    }

    let (to, mut events) = tokio::sync::mpsc::unbounded_channel();
    let hosting = service::RoundReply::new(SECOND, RunId(3), to).hosting();
    let mut kept = work::Work::default();
    let old_stop = matches!(change, InputChange::FullStop | InputChange::FastStop).then_some(10_000.0);
    let mut stop = Stop::never()
        .hosting(hosting)
        .check_ci(RunId(3), 1, &kept)
        .test_time(old_stop);
    stop.watch_prefixes(monitor.clone(), false);
    let starting = async {
        let notes = hub
            .host
            .start_prefix_completion(&branch, manifest, asking, &lot, &stop)
            .await;
        assert_eq!(notes.is_empty(), early != EarlyDispatch::Refused, "{notes:?}");
    };
    if early == EarlyDispatch::CrashAfterIntent {
        {
            tokio::pin!(starting);
            let (run, round, operation, reply) = loop {
                let event = tokio::select! {
                    () = &mut starting => panic!("the dispatch must wait for the write"),
                    event = events.recv() => event.expect("the dispatch intent"),
                };
                if let service::Message::HappenedAndKept {
                    event: engine::Event::CheckCi { run, round, operation },
                    kept: reply,
                    ..
                } = event
                {
                    break (run, round, operation, reply);
                }
            };
            assert!(
                hub.dispatched().is_empty(),
                "HTTP must wait for the intent acknowledgement"
            );
            assert!(
                matches!(&operation, CheckCiOperation::Dispatch { prefix_completion: Some(owned), .. } if *owned == lot)
            );
            let at = kept.tick();
            kept.keep_check_ci(work::CheckCi {
                at,
                run,
                round,
                operation,
            });
            reply.send(true).expect("the original send still waits");
        }
        assert!(hub.dispatched().is_empty(), "the process stopped before sending HTTP");
        let recovered = Stop::never().check_ci(RunId(3), 2, &kept);
        assert_prefix_choice_is_spent(&recovered, lot).await;
        return;
    }
    let written_at = work::Time(if dated { CLOCK_START } else { 1 });
    keep_check_operations_at(starting, &mut events, &mut kept, written_at).await;
    assert_eq!(hub.dispatched().len(), 2);
    assert!(kept.check_ci_of(RunId(3)).any(|entry| matches!(
        &entry.operation, CheckCiOperation::Dispatch { prefix_completion: Some(kept), .. } if *kept == lot
    )));
    assert_eq!(
        kept.check_ci_of(RunId(3))
            .filter(|entry| matches!(entry.operation, CheckCiOperation::DispatchReceipt { .. }))
            .count(),
        if matches!(
            early,
            EarlyDispatch::Refused | EarlyDispatch::Unlisted | EarlyDispatch::Dated(_)
        ) {
            0
        } else {
            2
        }
    );
    if let EarlyDispatch::Dated(how) = early {
        match how {
            Discovery::Unique => {}
            Discovery::Incomplete => hub.github().short_run_window(),
            Discovery::Ambiguous => {
                use crate::host::github::api::Api;
                let (branch, inputs) = hub
                    .dispatched()
                    .into_iter()
                    .find_map(|asked| match asked {
                        Asked::Dispatch {
                            workflow,
                            branch,
                            inputs,
                        } if workflow == "ci.yml" => Some((branch, inputs)),
                        _ => None,
                    })
                    .expect("the speculative dispatch");
                hub.github().dispatch("ci.yml", &branch, &inputs).await.unwrap();
            }
        }
        hub.github().list_existing_runs_only_by_date();
    }
    if early == EarlyDispatch::Refused {
        assert_prefix_choice_is_spent(&Stop::never().check_ci(RunId(3), 2, &kept), lot.clone()).await;
        hub.github().allow_dispatch_of("ci.yml");
        hub.github().allow_dispatch_of("fast.yml");
    }
    if early == EarlyDispatch::Cancelled {
        for workflow in ["fast.yml", "ci.yml"] {
            hub.github().finish_dispatched(workflow, &commits[1], "cancelled");
        }
    }
    if early == EarlyDispatch::CancelledDuringRead {
        hub.github().cancel_after_listing("ci.yml", &commits[1]);
    }
    if early == EarlyDispatch::FailedListing {
        hub.github()
            .refuse_runs_once("ci.yml", "HTTP 503: workflow listing is unavailable");
    }

    if early == EarlyDispatch::BeforeJobRerun {
        hub.github().rerun_after_artifact_read("ci.yml", &commits[1]);
    }
    if early == EarlyDispatch::AfterJobRerun {
        hub.github().extra_attempt_after_rerun();
    }
    if early == EarlyDispatch::RefusedFormalJobRerun {
        hub.github().refuse_rerun("HTTP 422: job rerun refused", false);
    }

    if matches!(
        change,
        InputChange::FullKind | InputChange::FastWork | InputChange::FullRunner
    ) {
        let cell = hub.host.given_cell();
        let mut given = (*cell.get()).clone();
        let ci = given.ci.as_mut().unwrap();
        match change {
            InputChange::FullKind => ci.full.kind_input = "kind".into(),
            InputChange::FastWork => ci.fast.work_input = "owner_work".into(),
            InputChange::FullRunner => ci.full.runners = vec!["nuc".into()],
            InputChange::None | InputChange::FullStop | InputChange::FastStop => unreachable!(),
        }
        cell.set(given);
        let refreshed = hub.host.given();
        let refreshed_request = Request {
            given: &refreshed,
            ..original_request
        };
        assert_eq!(
            hub.host.call(original_request, "ci.yml"),
            hub.host.call(refreshed_request, "ci.yml"),
            "the ordinary full call is unchanged",
        );
    }
    let mut recovered_rerun = None;
    let cancelled_rerun = matches!(early, EarlyDispatch::CancelledJobRerun { .. });
    if matches!(
        early,
        EarlyDispatch::UnconfirmedJobRerun | EarlyDispatch::RecoveredJobRerun | EarlyDispatch::CancelledJobRerun { .. }
    ) {
        use crate::host::github::api::Api;

        let id = kept
            .check_ci_of(RunId(3))
            .find_map(|entry| match &entry.operation {
                CheckCiOperation::DispatchReceipt { workflow, run, .. } if workflow == "ci.yml" => Some(run.id),
                _ => None,
            })
            .expect("the original workflow receipt");
        let at = kept.tick();
        kept.keep_check_ci(work::CheckCi {
            at,
            run: RunId(3),
            round: 1,
            operation: CheckCiOperation::Rerun { id, attempt: 2 },
        });
        if early == EarlyDispatch::UnconfirmedJobRerun {
            hub.github().rerun_externally(id);
        } else {
            let delayed = early != (EarlyDispatch::CancelledJobRerun { delayed: false });
            if delayed {
                hub.github().rerun_shows_after(24);
            }
            if cancelled_rerun {
                hub.github().reruns_are_cancelled();
            }
            hub.github()
                .rerun_job(sum_id)
                .await
                .expect("GitHub acknowledges the job rerun");
            let at = kept.tick();
            kept.keep_check_ci(work::CheckCi {
                at,
                run: RunId(3),
                round: 1,
                operation: CheckCiOperation::RerunAccepted { id, attempt: 2 },
            });
            use crate::host::github::api::{One, RunAt};
            let One::Run { run, .. } = hub.github().one_run(RunAt { id, attempt: None }, None).await.unwrap() else {
                panic!("the attempt must be visible when recovery starts");
            };
            assert!(run.completed);
            assert_eq!(run.attempt, Some(if delayed { 1 } else { 2 }));
            assert_eq!(run.cancelled(), !delayed);
            recovered_rerun = Some(id);
        }
    }
    monitor.close();
    if dated {
        clock.0.store(restarted_now, Ordering::Relaxed);
        let mut tuned = (*hub.host.tuned()).clone();
        tuned.start = Duration::from_secs(600);
        hub.host.take(tuned);
        assert!(kept.check_ci_of(RunId(3)).any(|entry| matches!(
            &entry.operation, CheckCiOperation::Dispatch { workflow, discovery_ms: Some(30_000), .. } if workflow == "ci.yml"
        ) && kept.time_of(entry.at) == Some(written_at)));
    }
    if restart {
        let (to, received) = tokio::sync::mpsc::unbounded_channel();
        events = received;
        let hosting = service::RoundReply::new(SECOND, RunId(3), to).hosting();
        stop = Stop::never().hosting(hosting).check_ci(RunId(3), 2, &kept);
        let monitor = std::sync::Arc::new(Checks::default());
        monitor.remember(1, stop.prefix_history());
        monitor.open(lot);
        stop.watch_prefixes(monitor, false);
    }
    if old_stop.is_some() {
        stop = stop.test_time(Some(20_000.0));
    }
    let asking = if restart { Asking::Round(RunId(3), 2) } else { asking };
    let ci_time = if early == EarlyDispatch::TooLong {
        900_000
    } else {
        60_000
    };
    let last = took(&[("ci.yml", ci_time), ("slow.yml", 600_000)], slow_part());
    let before = took(&[("slow.yml", 600_000)], None);
    let settings = hub.host.check_settings();
    let repository = Mutex::new(());
    let found = Found {
        last: &last,
        before: &before,
        searched: (WORK, searched),
    };
    let completing = keep_check_operations(
        hub.host
            .complete(&branch, manifest, &settings, found, asking, &repository, &mut stop),
        &mut events,
        &mut kept,
    );
    let completion = if dated {
        tokio::time::timeout(Duration::from_secs(5), completing)
            .await
            .expect("the original 30 s discovery window expired before the engine restarted")
    } else {
        completing.await
    };
    if early == EarlyDispatch::RefusedFormalJobRerun {
        let failed = completion.expect_err("GitHub's refusal must be reported");
        assert!(failed.why.contains("HTTP 422: job rerun refused"), "{failed:?}");
        assert_eq!(hub.github().reruns_asked(), [sum_id]);
        assert_eq!(
            counted(&hub).get(&("ci.yml".to_owned(), commits[1].clone())),
            Some(&1),
            "the original dispatch is the only full workflow"
        );
        assert!(
            kept.check_ci_of(RunId(3))
                .any(|entry| matches!(entry.operation, CheckCiOperation::RerunRefused { attempt: 2, .. }))
        );
        assert!(
            !kept
                .check_ci_of(RunId(3))
                .any(|entry| matches!(entry.operation, CheckCiOperation::RerunAccepted { .. }))
        );
        return;
    }
    if early == EarlyDispatch::TooLong {
        assert_eq!(completion.unwrap(), Completion::Unrun);
        assert_eq!(hub.dispatched().len(), 2, "only the speculative requests were sent");
        return;
    }
    if let EarlyDispatch::Dated(how) = early {
        match how {
            Discovery::Unique => {
                let Completion::Judged(verdict) = completion.unwrap() else {
                    panic!("the only eligible run is read");
                };
                assert!(verdict.failed.is_none() && verdict.held.is_none(), "{verdict:?}");
                assert!(kept.check_ci_of(RunId(3)).any(|entry| matches!(&entry.operation,
                    CheckCiOperation::Listed { workflow, confirmed: Some(_), .. } if workflow == "ci.yml")));
            }
            Discovery::Ambiguous | Discovery::Incomplete => {
                let failed = completion.expect_err("the dated listing does not prove ownership");
                let expected = if how == Discovery::Ambiguous {
                    "2 eligible runs"
                } else {
                    "dated listing was incomplete"
                };
                assert!(failed.why.contains(expected), "{failed:?}");
                assert!(!kept.check_ci_of(RunId(3)).any(|entry| matches!(&entry.operation,
                    CheckCiOperation::Listed { workflow, confirmed: Some(_), .. } if workflow == "ci.yml")));
            }
        }
        let c = counted(&hub);
        assert_eq!(
            c.get(&("ci.yml".to_owned(), commits[1].clone())),
            Some(&(if how == Discovery::Ambiguous { 2 } else { 1 }))
        );
        let since = CLOCK_START - super::super::fast::RUN_CLOCK_MARGIN.as_millis() as u64;
        let ci_windows: Vec<_> = hub
            .github()
            .asked()
            .into_iter()
            .filter_map(|asked| match asked {
                Asked::Since { workflow, since } if workflow == "ci.yml" => Some(since),
                _ => None,
            })
            .collect();
        assert_eq!(
            ci_windows,
            [since],
            "the dated request starts from the original dispatch time"
        );
        assert!(cancelled(&hub).is_empty());
        return;
    }
    if early == EarlyDispatch::Unlisted {
        let failed = completion.expect_err("a matching intent without a provable run holds formal completion");
        assert!(failed.why.contains("no eligible run"), "{failed:?}");
        let counts = counted(&hub);
        for workflow in ["fast.yml", "ci.yml"] {
            assert_eq!(counts.get(&(workflow.to_owned(), commits[1].clone())), Some(&1));
        }
        assert!(cancelled(&hub).is_empty());
        return;
    }
    if early == EarlyDispatch::UnconfirmedJobRerun {
        let failed = completion.expect_err("a matching attempt is not proof the job rerun was sent");
        assert!(
            failed.why.contains("GitHub did not confirm the job rerun"),
            "{failed:?}"
        );
        assert!(hub.github().reruns_asked().is_empty());
        assert_eq!(
            counted(&hub).get(&("ci.yml".to_owned(), commits[1].clone())),
            Some(&1),
            "formal completion does not dispatch the workflow with the unconfirmed rerun again"
        );
        return;
    }
    let completion = completion.expect("the host answers");
    let Completion::Judged(verdict) = completion else {
        panic!("formal completion did not judge: {completion:?}");
    };
    assert_eq!(verdict.failed.is_some(), change != InputChange::None, "{verdict:?}");
    assert!(verdict.held.is_none());
    if let Some(id) = recovered_rerun {
        let reads: Vec<_> = hub
            .github()
            .jobs_requested_at()
            .into_iter()
            .filter(|read| read.id == id)
            .map(|read| read.attempt)
            .collect();
        if cancelled_rerun {
            assert!(reads.is_empty(), "a cancelled rerun supplies no results: {reads:?}");
        } else {
            assert!(!reads.is_empty());
            assert!(reads.iter().all(|attempt| *attempt == Some(2)), "{reads:?}");
        }
    }
    if change.fast() {
        let mut fast = hub.dispatched().into_iter().filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. }
                if workflow == "fast.yml"
                    && inputs
                        .iter()
                        .any(|(key, value)| key == "commit" && value == &commits[1]) =>
            {
                Some(inputs)
            }
            _ => None,
        });
        let early = fast.next().expect("an early first check");
        let formal = fast.next().expect("a fresh first check");
        assert_ne!(early[1].1, formal[1].1);
        if change == InputChange::FastStop {
            assert_eq!(values_named(&hub, "fast.yml", "test_stop")[..2], [["10"], ["20"]]);
        } else {
            assert!(formal.iter().any(|(key, value)| key == "owner_work" && value == "2"));
        }
        return;
    }
    if job_rerun {
        let expected: &[u64] = if early == EarlyDispatch::BeforeJobRerun {
            &[]
        } else {
            std::slice::from_ref(&sum_id)
        };
        assert_eq!(hub.github().reruns_asked(), expected);
        let recorded: Vec<_> = kept
            .check_ci_of(RunId(3))
            .filter_map(|entry| match entry.operation {
                CheckCiOperation::Rerun { attempt, .. } => Some(attempt),
                _ => None,
            })
            .collect();
        assert_eq!(recorded, if expected.is_empty() { vec![] } else { vec![2] });
        let accepted: Vec<_> = kept
            .check_ci_of(RunId(3))
            .filter_map(|entry| match entry.operation {
                CheckCiOperation::RerunAccepted { attempt, .. } => Some(attempt),
                _ => None,
            })
            .collect();
        assert_eq!(accepted, recorded);
    }
    let counts = counted(&hub);
    let expected = if early.replaces() && !job_rerun && early != EarlyDispatch::CancelledDuringRead {
        2
    } else {
        1
    };
    assert_eq!(
        counts.get(&("fast.yml".to_string(), commits[1].clone())),
        Some(&expected)
    );
    assert_eq!(counts.get(&("slow.yml".to_string(), commits[1].clone())), Some(&1));
    let ci = hub
        .dispatched()
        .into_iter()
        .filter_map(|asked| match asked {
            Asked::Dispatch { workflow, inputs, .. }
                if workflow == "ci.yml"
                    && inputs
                        .iter()
                        .any(|(key, value)| key == "commit" && value == &commits[1]) =>
            {
                Some(inputs)
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    if matches!(
        change,
        InputChange::FullKind | InputChange::FullStop | InputChange::FullRunner
    ) {
        assert!(ci.len() > 1);
        assert_ne!(ci[0][1].1, ci[1][1].1);
        match change {
            InputChange::FullKind => {
                assert!(ci[1].iter().any(|(key, value)| key == "kind" && value == "check"));
            }
            InputChange::FullStop => {
                assert_eq!(values_named(&hub, "ci.yml", "test_stop")[..2], [["10"], ["20"]]);
            }
            InputChange::FullRunner => {
                assert_eq!(values_named(&hub, "ci.yml", "runner")[..2], [["github"], ["nuc"]]);
            }
            _ => unreachable!(),
        }
    } else if early.replaces() {
        assert_eq!(ci.len(), 2);
        assert_ne!(ci[0][1].1, ci[1][1].1);
    } else {
        assert_eq!(ci.len(), 1);
    }
}

/// Restores the owner's recorded choice before presenting a different candidate from refreshed workflow settings.
async fn assert_prefix_choice_is_spent(recovered: &Stop, lot: work::PrefixCompletion) {
    use crate::host::prefix::{Checks, Evidence};
    let monitor = Checks::default();
    assert!(recovered.prefix_history().contains(&lot));
    monitor.remember(1, recovered.prefix_history());
    monitor.open(lot);
    let workflow = "after-settings-refresh.yml";
    monitor.expect(
        BTreeMap::from([(workflow.into(), vec!["passing".into(), "red".into()])]),
        vec!["first".into(), "second".into()],
    );
    monitor.read(workflow, |call| {
        if call == "passing" {
            Evidence::Passed
        } else {
            Evidence::Failed
        }
    });
    assert_eq!(monitor.reserved_branch(1).as_deref(), Some("second"));
    assert!(monitor.closed());
    assert_eq!(monitor.selected(0).await, None);
}

pub(super) async fn keep_check_operations<T>(
    asked: impl Future<Output = T>,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
    work: &mut work::Work,
) -> T {
    keep_check_operations_at(asked, events, work, work::Time(1)).await
}

async fn keep_check_operations_at<T>(
    asked: impl Future<Output = T>,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<service::Message>,
    work: &mut work::Work,
    written_at: work::Time,
) -> T {
    tokio::pin!(asked);
    loop {
        tokio::select! {
            result = &mut asked => return result,
            event = events.recv() => {
                if let service::Message::HappenedAndKept {
                    event: engine::Event::CheckCi { run, round, operation },
                    kept,
                    ..
                } = event.expect("the owner is listening") {
                    let at = work.tick();
                    work.moments.push(work::Moment { from: at, at: written_at, launch: None, applied: None });
                    work.keep_check_ci(work::CheckCi { at, run, round, operation });
                    kept.send(true).expect("the dispatch is waiting for this write");
                }
            }
        }
    }
}

// A lot of four whose third commit is the first that fails `slow.yml`: the whole check of the second commit asks only
// for `ci.yml`, which the search did not run there, reads the search's run of `slow.yml`, passes, and records both runs
// on the commit. Fails where `slow.yml` is run again on a commit it passed, where `ci.yml` is not run there, or where
// the record does not name the runs the commit was judged by.
#[tokio::test]
async fn the_works_before_a_red_workflow_run_only_the_other_workflows_on_their_last_commit() {
    let hub = Hub::new().with(super::again::two_full).with(super::record::publishing);
    let commits = four(&hub).await;
    let green = || Some(("test-results", fast::junit_green()));
    for commit in &commits {
        let ci = vec![
            lasting("lint", Outcome::Passed, 60),
            lasting("test", Outcome::Passed, 60),
        ];
        hub.github().of_workflow("ci.yml", commit, ci, green());
    }
    for commit in &commits[..2] {
        let slow = vec![lasting("proof", Outcome::Passed, 600)];
        hub.github().of_workflow("slow.yml", commit, slow, green());
    }
    for commit in &commits[2..] {
        let slow = vec![lasting("proof", red(), 600)];
        hub.github().of_workflow("slow.yml", commit, slow, green());
    }
    let main = hub.main_on_github();
    hub.github()
        .of_workflow("slow.yml", &main, vec![passed("proof")], green());
    let asking = hub.round();
    let judged = lot_judged(&hub, &commits, asking).await;
    assert_eq!(judged.red.as_ref().map(|(at, _)| *at), Some(2), "{judged:?}");
    let before = judged.before.clone().expect("the second commit passed its step");
    let (to, mut said) = tokio::sync::mpsc::unbounded_channel();
    let reply = service::RoundReply::new(WORK, RunId(1), to);
    let mut stop = Stop::never().hosting(reply.hosting());
    let completion = completed(&hub, &commits, &judged.last, &before, asking, &mut stop).await;
    let Completion::Judged(verdict) = completion else {
        panic!("judged: {completion:?}")
    };
    assert_eq!((&verdict.failed, &verdict.held), (&None, &None), "{verdict:?}");
    let runs = counted(&hub);
    let of_second = |workflow: &str| runs.get(&(workflow.to_string(), commits[1].clone())).copied();
    assert_eq!(
        (of_second("ci.yml"), of_second("slow.yml")),
        (Some(1), Some(1)),
        "{runs:?}"
    );
    let made = hub.github().check_runs_made();
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].0, commits[1], "{made:?}");
    for workflow in ["ci.yml", "slow.yml"] {
        assert!(made[0].1.text.contains(workflow), "{}", made[0].1.text);
    }
    // The work that completes the prefix keeps a reading of every workflow, the searched one's among them, under one
    // asking on the commit that merges: what the merge gives main and the merged checks' history is read from these.
    let readings = super::ends::timed(&mut said);
    let full: Vec<_> = (readings.iter())
        .filter(|r| r.source == work::timed::Source::Full)
        .collect();
    let of: BTreeSet<_> = full.iter().map(|r| (r.workflow.as_str(), r.commit.as_str())).collect();
    let second = commits[1].as_str();
    assert_eq!(
        of,
        BTreeSet::from([("ci.yml", second), ("slow.yml", second)]),
        "{readings:?}"
    );
    let askings: BTreeSet<_> = full.iter().map(|r| r.asking.as_str()).collect();
    assert_eq!(askings.len(), 1, "{readings:?}");
}

// The verdict on a failed commit, asked for again once every run of it has ended, as after the engine started again,
// with the jobs of `ci.yml` read after `slow.yml` has failed it, is the verdict of the first reading, the time of both
// workflows in it, and the works before the failing one are judged by it. Fails where the verdict leaves out a workflow
// that had ended because it was read after the one that failed.
#[tokio::test]
async fn a_verdict_read_again_holds_a_workflow_read_after_the_failing_one() {
    let hub = Hub::new().with(super::again::two_full);
    let commits = four(&hub).await;
    let green = || Some(("test-results", fast::junit_green()));
    for (at, commit) in commits[1..3].iter().enumerate() {
        let ci = vec![
            lasting("lint", Outcome::Passed, 60),
            lasting("test", Outcome::Passed, 60),
        ];
        hub.github().of_workflow("ci.yml", commit, ci, green());
        let came = if at == 0 { Outcome::Passed } else { red() };
        let slow = vec![lasting("proof", came, 600)];
        hub.github().of_workflow("slow.yml", commit, slow, green());
    }
    let main = hub.main_on_github();
    hub.github()
        .of_workflow("slow.yml", &main, vec![passed("proof")], green());
    let asking = hub.round();
    let first = lot_judged(&hub, &commits[2..3], asking).await;
    hub.github().delay_next_jobs(Duration::from_millis(10));
    let again = lot_judged(&hub, &commits[2..3], asking).await;
    // Only the verdict's text may differ: the host that judged it first keeps what it read on main's head.
    let of = |v: &Verdict| {
        (
            v.took.clone(),
            v.by.clone(),
            v.notes.clone(),
            v.observations.clone(),
            v.budgets.clone(),
        )
    };
    assert_eq!(of(&again.last), of(&first.last));
    let before = took(&[("slow.yml", 600_000)], None);
    let completion = completed(&hub, &commits, &again.last, &before, asking, &mut Stop::never()).await;
    assert!(matches!(completion, Completion::Judged(_)), "{completion:?}");
}

// The check of the works before the failing one, stopped once it has asked for a run and given again to the same round,
// as after the engine started again, reads the runs asked for and passes. Fails where a workflow is asked for twice on
// their last commit.
#[tokio::test]
async fn the_check_of_the_works_before_the_failing_one_given_again_asks_for_nothing_twice() {
    let hub = Hub::new().with(super::again::two_full);
    let commits = four(&hub).await;
    for workflow in ["ci.yml", "slow.yml"] {
        let green = Some(("test-results", fast::junit_green()));
        hub.github()
            .of_workflow(workflow, &commits[1], vec![passed("lint"), passed("test")], green);
    }
    hub.github().runs_go_on();
    let last = took(&[("ci.yml", 60_000), ("slow.yml", 600_000)], slow_part());
    let before = took(&[("slow.yml", 600_000)], None);
    let (searched, asking) = (hub.round(), hub.round());
    let (tell, told) = tokio::sync::watch::channel(false);
    let mut stop = Stop::told_by(told);
    let checking = completed_by(&hub, &commits, &last, &before, searched, asking, &mut stop);
    let stopping = async {
        while hub.dispatched().len() < 2 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        tell.send(true).expect("the check listens");
    };
    let both = async { tokio::join!(checking, stopping) };
    let (first, ()) = tokio::time::timeout(Duration::from_secs(5), both)
        .await
        .expect("a run is asked for, and the stop ends the round");
    assert_eq!(first, Completion::Stopped);
    let mut unstopped = Stop::never();
    let again = completed_by(&hub, &commits, &last, &before, searched, asking, &mut unstopped);
    // Every run asked for ends, those of the stopped check and any asked for now, which the count below shows.
    let finishing = async {
        loop {
            hub.github().finish_runs();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    let again = async {
        tokio::select! {
            judged = again => judged,
            () = finishing => unreachable!("the runs are finished until the check ends"),
        }
    };
    let again = tokio::time::timeout(Duration::from_secs(5), again)
        .await
        .unwrap_or_else(|why| panic!("{why}: {:?}", counted(&hub)));
    let Completion::Judged(verdict) = again else {
        panic!("judged: {again:?}")
    };
    assert_eq!(verdict.failed, None, "{verdict:?}");
    let runs = counted(&hub);
    assert!(runs.values().all(|asked| *asked == 1), "{runs:?}");
}

// The whole check of the works before the failing one is not run where what is left of it would take as long as checking
// them again (a workflow that passed took longer than what failed), where only tests failed the lot's last commit, or
// where the step did not run what failed. Nothing is then asked of GitHub. Fails where a run is asked for.
#[tokio::test]
async fn the_works_before_the_failing_one_are_not_checked_where_that_would_save_nothing() {
    let hub = Hub::new().with(super::again::two_full);
    let commits = four(&hub).await;
    let named = Part::Named {
        tests: vec!["tools::tests::b".to_string()],
        checks: Vec::new(),
        new_tests: Vec::new(),
    };
    let step = took(&[("slow.yml", 600_000)], None);
    let cases = [
        (
            took(&[("ci.yml", 900_000), ("slow.yml", 600_000)], slow_part()),
            step.clone(),
        ),
        (
            took(&[("ci.yml", 60_000), ("slow.yml", 600_000)], Some(named)),
            step.clone(),
        ),
        (
            took(&[("ci.yml", 60_000), ("slow.yml", 600_000)], slow_part()),
            took(&[], None),
        ),
        // The last commit's time of the failed workflow spans a job run again: the step's time is what it takes.
        (
            took(&[("ci.yml", 700_000), ("slow.yml", 1_300_000)], slow_part()),
            step.clone(),
        ),
    ];
    for (last, before) in cases {
        let completion = completed(&hub, &commits, &last, &before, hub.round(), &mut Stop::never()).await;
        assert_eq!(completion, Completion::Unrun, "{last:?}");
    }
    assert!(hub.dispatched().is_empty(), "{:?}", hub.dispatched());
}

// The tests of the whole check of the works before the failing one took longer than the history of their machine says:
// the full workflows are not run again for time and a new test over the limit is not run again, the check fails, and
// nothing is recorded on the commit. Fails where anything is run a second time, or the works pass past the history.
#[tokio::test]
async fn a_check_of_the_works_before_the_failing_one_past_the_history_is_not_run_again_for_time() {
    let hub = Hub::limited().with(super::record::publishing);
    let commits = four(&hub).await;
    let xml = r#"<testsuites><properties><property name="machine" value="m"/></properties><testsuite name="carry"><testcase name="tools::tests::a" time="0.5"/><testcase name="a_slow_new_test" time="0.3"/></testsuite></testsuites>"#;
    let results = vec![("test.xml".to_string(), xml.as_bytes().to_vec())];
    hub.github().of_workflow(
        "ci.yml",
        &commits[1],
        vec![passed("lint"), passed("test")],
        Some(("test-results", results)),
    );
    let slow: Case = ("carry", "a_slow_new_test", true, 300);
    fast_in_turn(&hub, &commits[1], &[&[slow], &[slow]]);
    let entries = entries_for(&commits[..2]);
    let (place, main) = (hub.place(), hub.main_on_github());
    let last = took(&[("ci.yml", 60_000)], Some(Part::Workflows(vec!["ci.yml".to_string()])));
    let before = took(&[("ci.yml", 60_000)], None);
    let found = Found {
        last: &last,
        before: &before,
        searched: (WORK, hub.round()),
    };
    let mut stop = Stop::never().suites(super::ends::history_of_m_suites(20));
    let completion = (hub.host)
        .complete(
            &second_branch(&place),
            Manifest::new(&main, &entries).expect("a lot of two"),
            &hub.host.check_settings(),
            found,
            hub.round(),
            &Mutex::new(()),
            &mut stop,
        )
        .await
        .expect("the host answers");
    let Completion::Judged(verdict) = completion else {
        panic!("judged: {completion:?}")
    };
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert_eq!(counted(&hub).values().copied().collect::<Vec<_>>(), [1]);
    assert!(hub.github().check_runs_made().is_empty());
}

// A full workflow the search did not run on the commit of the works before the failing one is red there and passes on
// main: the whole check of those works fails, and nothing is recorded on the commit. Fails where the verdict is made of
// the search's runs alone, or a red workflow lets the works land.
#[tokio::test]
async fn a_red_workflow_the_search_did_not_run_fails_the_whole_check_of_the_works_before_the_failing_one() {
    let hub = Hub::new().with(super::again::two_full).with(super::record::publishing);
    let commits = four(&hub).await;
    let green = || Some(("test-results", fast::junit_green()));
    let ci = vec![passed("lint"), check("test", red())];
    hub.github().of_workflow("ci.yml", &commits[1], ci, green());
    let main = hub.main_on_github();
    let ci = vec![passed("lint"), passed("test")];
    hub.github().of_workflow("ci.yml", &main, ci, green());
    hub.github()
        .of_workflow("slow.yml", &commits[1], vec![passed("proof")], green());
    let failed = Some(Part::Workflows(vec!["slow.yml".to_string()]));
    let last = took(&[("ci.yml", 60_000), ("slow.yml", 600_000)], failed);
    let before = took(&[("slow.yml", 600_000)], None);
    let completion = completed(&hub, &commits, &last, &before, hub.round(), &mut Stop::never()).await;
    let Completion::Judged(verdict) = completion else {
        panic!("judged: {completion:?}")
    };
    assert!(verdict.failed.is_some(), "{verdict:?}");
    assert!(hub.github().check_runs_made().is_empty());
}

// `ci.yml` has both a time on the lot's last commit and a usual time, one shorter and one longer than what `slow.yml`
// took on the step: the time on the last commit decides. Fails where the usual time is taken first, or the longer of the
// two.
#[test]
fn a_workflow_with_a_time_on_the_last_commit_is_compared_by_it_and_not_by_its_usual_time() {
    let both = ["ci.yml".to_string(), "slow.yml".to_string()];
    let before = took(&[("slow.yml", 600_000)], None);
    for (on_last, usual, shorter) in [(700_000, 60_000, false), (60_000, 700_000, true)] {
        let last = took(&[("ci.yml", on_last), ("slow.yml", 600_000)], slow_part());
        let usual = [("ci.yml".to_string(), usual)].into();
        let judged = super::super::rest_is_shorter(&both, &both[1..], &last, &before, &usual);
        assert_eq!(judged, shorter, "took {on_last}, usual {usual:?}");
    }
}
