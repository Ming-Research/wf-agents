//! The repository's CI workflows as the engine relies on them. The engine runs the workflows the project declares
//! (`ci` in wf-agents.toml) by hand on the commit it gives, finds its own run by the value it gives (`call`) in the
//! run's name, and judges a run by the conclusions of its jobs and by the JUnit of its tests, or of its timings, in the
//! artifact `test-results`; so a job renamed, or added to the wrong workflow, or a trigger changed, or JUnit left out,
//! changes what a green run means. GitHub is the reference for the workflow syntax; the comments at the head of each
//! workflow say what it must and must not hold.

#[macro_use]
extern crate test_support;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn workflow(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The lines under a key at the top of a workflow file, up to the next top-level key: comments and blank lines left out.
fn block<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    let head = format!("{key}:");
    let mut out = Vec::new();
    for l in text.lines().skip_while(|l| !l.starts_with(&head)).skip(1) {
        let trimmed = l.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !l.starts_with(' ') {
            break;
        }
        out.push(l);
    }
    out
}

/// The keys one level down in a block: those at its smallest indentation.
fn children(lines: &[&str]) -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let Some(least) = lines.iter().map(|l| indent(l)).min() else {
        return Vec::new();
    };
    (lines.iter())
        .filter(|l| indent(l) == least)
        .filter_map(|l| l.trim().split_once(':').map(|(k, _)| k.to_string()))
        .collect()
}

/// The lines of one key of a block, its own included: from its line to the next key at its indentation.
fn under<'a>(lines: &[&'a str], key: &str) -> Vec<&'a str> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let Some(at) = lines.iter().position(|l| l.trim().strip_suffix(':') == Some(key)) else {
        return Vec::new();
    };
    let depth = indent(lines[at]);
    let rest = lines[at + 1..].iter().take_while(|l| indent(l) > depth);
    std::iter::once(lines[at]).chain(rest.copied()).collect()
}

/// Each script a workflow runs, with the line its `run:` stands on: what follows `run:` on that line, or the lines under
/// `run: |` without their indentation, as GitHub gives them to the shell.
fn scripts(text: &str) -> Vec<(usize, String)> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        let Some(rest) = line.trim().trim_start_matches("- ").strip_prefix("run:") else {
            continue;
        };
        // A block that keeps its lines is `|`, with `-` or `+` for the line breaks at its end. A folded one, `>`, joins
        // its lines into one, which this does not do: no script is written so, and one that is fails here.
        let block = rest.trim();
        assert!(!block.starts_with('>'), "line {}: a folded script is not read", at + 1);
        if !matches!(block, "|" | "|-" | "|+") {
            out.push((at + 1, block.to_string()));
            continue;
        }
        let body: Vec<&str> = (lines[at + 1..].iter().copied())
            .take_while(|l| l.trim().is_empty() || indent(l) > indent(line))
            .collect();
        let written = body.iter().filter(|l| !l.trim().is_empty());
        let least = written.map(|l| indent(l)).min().unwrap_or(0);
        let script: Vec<&str> = body.iter().map(|l| l.get(least..).unwrap_or("")).collect();
        out.push((at + 1, script.join("\n")));
    }
    out
}

// The full workflow keeps a job `check` that is red whenever `scope`, `tree` or a job of the code did not pass, cancelled
// ones included, and that makes the JUnit of those jobs one artifact. The four jobs of the code need `scope` and do not
// run where it says only the design tree changed, and none of them runs for a fork's pull request: `scope` and `tree`
// run on GitHub's machines for a fork too, so the guard is on each job of the code.
#[test]
fn the_full_workflow_keeps_the_checks_a_merge_waits_for() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let names = children(&jobs);
    for want in ["scope", "tree", "page", "page-tests", "lint", "test", "check"] {
        assert!(names.iter().any(|n| n == want), "no job {want} in {names:?}");
    }
    let check = under(&jobs, "check").join("\n");
    assert!(
        check.contains("needs: [scope, tree, page, page-tests, lint, test]"),
        "{check}"
    );
    assert!(check.contains("if: ${{ always() &&"), "{check}");
    assert!(check.contains(r#"[ "$r" = success ] || red=true"#), "{check}");
    for job in ["scope", "tree", "page", "check"] {
        assert!(
            !under(&jobs, job).iter().any(|l| l.starts_with("    name:")),
            "the job {job} is given another name, which the engine would not find"
        );
    }
    let tests = under(&jobs, "page-tests");
    assert!(tests.contains(&"    name: page tests"), "{tests:?}");
    for job in ["page", "page-tests", "lint", "test"] {
        let lines = under(&jobs, job);
        let condition = lines
            .iter()
            .find(|l| l.starts_with("    if:"))
            .copied()
            .unwrap_or_default();
        assert!(lines.contains(&"    needs: scope"), "{job} does not need scope");
        assert!(
            condition.contains("needs.scope.outputs.tree_only != 'true'"),
            "{job} runs where only the design tree changed: {condition}"
        );
        assert!(
            condition.contains("github.event.pull_request.head.repo.full_name == github.repository"),
            "{job} runs for a fork's pull request: {condition}"
        );
    }
    for job in ["scope", "tree"] {
        let lines = under(&jobs, job);
        assert!(
            lines.iter().any(|l| l.trim() == "runs-on: ubuntu-24.04"),
            "{job} is not on GitHub's machines"
        );
    }
}

// `scope` says only the design tree changed where GitHub lists at least one file of the change, fewer than the 300 it
// stops at, and every file and every old path of a renamed file is under `design/`; where the answer is missing, not what
// it should be, or lists a file outside, it says not, and every job runs. The script of the step that says it is run
// under bash on made answers: a wrong "only the tree" skips the whole suite, and no other test reaches it. About twenty
// milliseconds a case, which is the start of python.
#[test]
fn scope_says_only_the_design_tree_changed_only_where_every_file_listed_is_in_it() {
    let text = workflow("ci.yml");
    let found: Vec<String> = (scripts(&text).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("tree_only="))
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that say where only the tree changed");
    let files = |names: &[&str]| {
        let files: Vec<String> = names.iter().map(|n| format!(r#"{{"filename":"{n}"}}"#)).collect();
        format!(r#"{{"files":[{}]}}"#, files.join(","))
    };
    let many = |count: usize| {
        let names: Vec<String> = (0..count).map(|n| format!("design/a{n}.md")).collect();
        files(&names.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let renamed = r#"{"files":[{"filename":"design/moved.rs","previous_filename":"crates/carry/src/moved.rs","status":"renamed"}]}"#;
    let renamed_within =
        r#"{"files":[{"filename":"design/b.md","previous_filename":"design/a.md","status":"renamed"}]}"#;
    let cases: [(&str, Option<String>, &str); 14] = [
        ("one file of the tree", Some(files(&["design/decisions/a.md"])), "true"),
        (
            "several, one the check's own",
            Some(files(&["design/README.md", "design/lint.py"])),
            "true",
        ),
        (
            "a file renamed within the tree",
            Some(renamed_within.to_string()),
            "true",
        ),
        ("299 files, all of the tree", Some(many(299)), "true"),
        (
            "a file of the code beside the tree's",
            Some(files(&["design/a.md", "crates/carry/src/lib.rs"])),
            "false",
        ),
        (
            "a file whose name only begins like the tree's",
            Some(files(&["design-notes/a.md"])),
            "false",
        ),
        (
            "a file renamed out of the code into the tree",
            Some(renamed.to_string()),
            "false",
        ),
        ("no file listed", Some(files(&[])), "false"),
        ("300 files, which GitHub may have cut", Some(many(300)), "false"),
        (
            "no files key, as GitHub answers a request it refuses",
            Some(r#"{"message":"Not Found"}"#.to_string()),
            "false",
        ),
        ("files that are no list", Some(r#"{"files":null}"#.to_string()), "false"),
        ("an entry with no name", Some(r#"{"files":[{}]}"#.to_string()), "false"),
        ("an answer that is no JSON", Some("not json".to_string()), "false"),
        ("no answer, the request having failed", None, "false"),
    ];
    for (case, answer, says) in cases {
        let dir = tempfile::tempdir().unwrap();
        if let Some(answer) = answer {
            std::fs::write(dir.path().join("compare.json"), answer).unwrap();
        }
        let out = dir.path().join("output");
        let env = [
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("GITHUB_OUTPUT", out.to_str().unwrap()),
        ];
        run_script(&found[0], dir.path(), &env);
        assert_eq!(read(&out), format!("tree_only={says}\n"), "{case}");
    }
}

// Where `scope` says only the design tree changed, `check` is red unless `scope` and `tree` passed, and a job of the code
// that did not run is no fault; anywhere else a job of the code that was skipped, cancelled or failed makes it red. A
// few milliseconds each, under bash, the `gh` that reads the failed jobs' logs stood in for.
#[test]
fn check_passes_a_run_of_only_the_design_tree_and_is_red_for_a_job_not_run_anywhere_else() {
    let text = workflow("ci.yml");
    let found: Vec<String> = (scripts(&text).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("red=false"))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "scripts of ci.yml that sum up the jobs: {}",
        found.len()
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(&gh, "gh() { return 1; }\n").unwrap();
    let run = |scope: &str, tree: &str, code: [&str; 4], tree_only: &str| {
        let [page, tests, lint, test] = code;
        let env = [
            ("SCOPE", scope),
            ("TREE", tree),
            ("PAGE", page),
            ("PAGE_TESTS", tests),
            ("LINT", lint),
            ("TEST", test),
            ("TREE_ONLY", tree_only),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        try_script(&found[0], dir.path(), &env).0
    };
    let ok = ["success"; 4];
    let skipped = ["skipped"; 4];
    assert!(run("success", "success", ok, "false"), "a run of the whole code passes");
    assert!(
        run("success", "success", skipped, "true"),
        "a run of only the tree passes"
    );
    assert!(
        !run("success", "success", skipped, "false"),
        "jobs not run where the code changed"
    );
    assert!(
        !run("success", "success", skipped, ""),
        "jobs not run where `scope` said nothing"
    );
    assert!(!run("success", "failure", skipped, "true"), "the tree check failed");
    assert!(
        !run("success", "skipped", skipped, "true"),
        "the tree check did not run"
    );
    assert!(!run("failure", "success", skipped, "true"), "`scope` failed");
    assert!(!run("skipped", "success", skipped, ""), "`scope` did not run");
    assert!(
        !run(
            "success",
            "success",
            ["success", "cancelled", "success", "success"],
            "true"
        ),
        "a job of the code cancelled, though only the tree changed"
    );
    assert!(
        !run(
            "success",
            "success",
            ["success", "success", "failure", "success"],
            "false"
        ),
        "a job of the code failed"
    );
}

// The jobs `check` prints the logs of are chosen by the filter it gives `gh --jq`: reference is jq's own semantics, which
// the filter is run through here, on made lists of the run's jobs, with a `gh` that applies the filter it is given to the
// list and answers a log request with one line. Where only the design tree changed, a job of the code that was skipped
// is not listed, and one that failed or has not ended is; anywhere else a skipped one is listed too. A job of another
// name (`check` itself) is never listed. About fifteen milliseconds a case (bash and jq start); the stub of the test
// before this one answers nothing, so the filter is read by no other test.
#[test]
fn check_lists_the_jobs_that_did_not_pass_and_leaves_out_those_not_run_for_a_change_of_only_the_tree() {
    let text = workflow("ci.yml");
    let found: Vec<String> = (scripts(&text).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("red=false"))
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that sum up the jobs");
    let dir = tempfile::tempdir().unwrap();
    let jobs = r#"{"jobs":[
        {"id":1,"name":"scope","conclusion":"success"},
        {"id":2,"name":"tree","conclusion":"success"},
        {"id":3,"name":"page","conclusion":"skipped"},
        {"id":4,"name":"page tests","conclusion":null,"status":"queued"},
        {"id":5,"name":"lint","conclusion":"skipped"},
        {"id":6,"name":"test","conclusion":"failure"},
        {"id":7,"name":"check","conclusion":null,"status":"in_progress"}]}"#;
    std::fs::write(dir.path().join("jobs.json"), jobs).unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(
        &gh,
        r#"gh() {
  local filter="" a
  while [ $# -gt 0 ]; do
    if [ "$1" = --jq ]; then filter=$2; fi
    a=$1; shift
  done
  if [ -n "$filter" ]; then jq -r "$filter" "$RUNNER_TEMP/jobs.json"; else echo "log line"; fi
}
"#,
    )
    .unwrap();
    let run = |tree_only: &str, tree: &str, others: &str| {
        let env = [
            ("SCOPE", "success"),
            ("TREE", tree),
            ("PAGE", others),
            ("PAGE_TESTS", others),
            ("LINT", others),
            ("TEST", "failure"),
            ("TREE_ONLY", tree_only),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        let (ok, said) = try_script(&found[0], dir.path(), &env);
        assert!(!ok, "a run with a failed job ends red: {said}");
        said.lines()
            .find(|l| l.starts_with("Did not pass:"))
            .unwrap_or_else(|| panic!("no line of the jobs that did not pass: {said}"))
            .to_string()
    };
    assert_eq!(
        run("true", "success", "skipped"),
        "Did not pass: page tests, test.",
        "only the tree changed: the skipped jobs of the code are left out"
    );
    assert_eq!(
        run("false", "success", "skipped"),
        "Did not pass: page, page tests, lint, test.",
        "the code changed: a skipped job is one that did not pass"
    );
    assert_eq!(
        run("", "success", "skipped"),
        "Did not pass: page, page tests, lint, test.",
        "`scope` said nothing"
    );
}

// The full workflow runs when the engine asks for it by hand, and on each pull request into `main` that is neither a
// work's nor a fork's, and on no push: the engine reads only the runs it asked for, which the pull request of a work's
// branch would only repeat; a fork's code must not run on the owner's machine; and nothing reads a push to `main`.
#[test]
fn the_full_workflow_runs_by_hand_and_on_the_pull_requests_of_neither_a_work_nor_a_fork() {
    let text = workflow("ci.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["workflow_call", "workflow_dispatch", "pull_request"]);
    let branches: Vec<&str> = (under(&on, "pull_request").iter())
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(branches, ["main"], "the branches of pull_request");
    assert!(
        !text.contains("refs/heads/next") && !text.lines().any(|l| l.trim() == "- next"),
        "the branch `next` is no part of the workflow"
    );
    let jobs = block(&text, "jobs");
    // The prefix of a work's branch is the engine's: ci.yml must name the one the engine gives its branches.
    let branch = carry::git::place(Path::new("/data"), "tag", store::WorkNumber(1)).branch;
    assert!(branch.starts_with(carry::git::BRANCH_PREFIX), "{branch}");
    let work = format!("!startsWith(github.head_ref, '{}')", carry::git::BRANCH_PREFIX);
    // What each job's own `if` says is checked whole, not by its parts: the same parts joined by other operators run a
    // fork's code on the owner's machine or red a work's pull request, and nothing before the merge evaluates them.
    // The jobs of the code also stay out of a run where only the design tree changed, as `scope` says.
    let guard = format!(
        "if: ${{{{ needs.scope.outputs.tree_only != 'true' && (github.event_name != 'pull_request' || (github.event.pull_request.head.repo.full_name == github.repository && {work})) }}}}"
    );
    // `scope` and `tree` build nothing and run on GitHub's machines, so a fork's pull request gets them; a work's of this
    // repository does not, as with `check`.
    let light = format!(
        "if: ${{{{ github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work} }}}}"
    );
    // `check` is skipped with the rest on a work's pull request of this repository, so that the run is not red there; on a
    // fork's, whatever its branch is called, it stays, red, since its jobs are skipped.
    let check = format!(
        "if: ${{{{ always() && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work}) }}}}"
    );
    for (job, want) in [
        ("scope", &light),
        ("tree", &light),
        ("page", &guard),
        ("page-tests", &guard),
        ("lint", &guard),
        ("test", &guard),
        ("check", &check),
    ] {
        // The job's own condition stands at the job's indentation; those of its steps are deeper.
        let own: Vec<&str> = (under(&jobs, job).into_iter())
            .filter(|l| l.starts_with("    if:"))
            .map(str::trim)
            .collect();
        assert_eq!(own, [want.as_str()], "the condition of the job {job}");
    }
}

// A workflow the engine runs by hand takes the commit to test and the value that finds its run, and its name holds that
// value, so that the engine tells its run from every other of the workflow; each job tests that commit.
#[test]
fn each_workflow_the_engine_runs_takes_a_commit_and_a_call_and_names_its_run_by_the_call() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        for input in ["commit", "call"] {
            assert!(
                inputs.iter().any(|i| i == input),
                "{file}: no input {input} in {inputs:?}"
            );
        }
        let run_name = text.lines().find(|l| l.starts_with("run-name:")).unwrap_or_default();
        assert!(run_name.contains("inputs.call"), "{file}: {run_name:?}");
    }
    let jobs = workflow("ci.yml");
    let jobs = block(&jobs, "jobs");
    for job in ["scope", "tree", "page", "page-tests"] {
        assert!(
            under(&jobs, job)
                .iter()
                .any(|l| l.trim() == "ref: ${{ inputs.commit }}"),
            "the checkout of {job} is not at the commit given"
        );
    }
}

// The jobs that compile the Rust work in the directory the owner's machine keeps for the work (`work`), each in the
// role's own: both workflows take it, at the commit given, so that what one built serves the other, and give it back
// whatever became of the steps between. The script comes with the workflow's own commit, main's where the engine runs
// it, and not with the commit tested, which may be older than the script.
#[test]
fn each_job_that_compiles_takes_the_directory_of_the_work_and_gives_it_back() {
    let name = [
        ("fast.yml", "${{ inputs.work || runner.name }}", "${{ inputs.commit }}"),
        (
            "ci.yml",
            "${{ inputs.work || github.event.number && format('pr-{0}', github.event.number) || runner.name }}",
            "${{ inputs.commit || github.sha }}",
        ),
    ];
    for (file, name, commit) in name {
        let text = workflow(file);
        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        assert!(
            inputs.iter().any(|i| i == "work"),
            "{file}: no input work in {inputs:?}"
        );
        let jobs = block(&text, "jobs");
        for role in ["lint", "test"] {
            let lines = under(&jobs, role);
            let job: Vec<&str> = lines.iter().map(|l| l.trim().trim_start_matches("- ")).collect();
            let at = |line: &str| {
                let found: Vec<usize> = (0..job.len()).filter(|n| job[*n] == line).collect();
                assert_eq!(found.len(), 1, "{file}: {role}: {line:?} is there once");
                found[0]
            };
            assert!(
                at("path: workflow")
                    < at(&format!(
                        "run: bash workflow/.github/work-build.sh take \"$NAME\" {role} \"$COMMIT\""
                    )),
                "{file}: {role}: the script is checked out before it is run"
            );
            at(&format!("NAME: {name}"));
            at(&format!("COMMIT: {commit}"));
            let back = at(&format!("run: bash workflow/.github/work-build.sh release {role}"));
            assert_eq!(back, job.len() - 1, "{file}: {role}: the directory is given back last");
            assert_eq!(job[back - 1], "if: ${{ always() }}", "{file}: {role}");
            assert!(
                !job.iter().any(|l| l.starts_with("ref:")),
                "{file}: {role}: the script is checked out at another commit than the workflow's"
            );
        }
    }
}

// What a new work starts from is built by the commands of the jobs that use it, or cargo takes none of it for theirs:
// of the tests, what is built before they run. The workflow that builds it, and removes what is of no more use, runs on
// a push to main and once a day, and for no pull request, whose code it would run on the owner's machine.
#[test]
fn what_a_new_work_starts_from_is_built_as_the_jobs_build_and_for_no_pull_request() {
    let text = workflow("work-builds.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["push", "schedule"]);
    let branches: Vec<&str> = (under(&on, "push").iter())
        .map(|l| l.trim())
        .filter(|l| l.starts_with("branches:"))
        .collect();
    assert_eq!(branches, ["branches: [main]"]);
    let build = script_of("work-builds.yml", "cargo clean");
    let built = |marker: &str| {
        let mut lines = build.lines().map(str::trim).filter(|l| l.starts_with(marker));
        lines.next().unwrap_or_else(|| panic!("no {marker}: {build}"))
    };
    let tests = built("cargo nextest run");
    let tests = tests.strip_suffix(" --no-run").expect("it runs no test");
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        assert!(
            text.contains(&format!("{tests} ")),
            "{file} does not build the tests by {tests:?}"
        );
        let lint = built("cargo clippy");
        assert!(
            text.contains(&format!("run: {lint}\n")),
            "{file} does not lint by {lint:?}"
        );
    }
}

// A test's stop comes from the engine: the line it gives as the input `test_stop`, in whole seconds, is put in a copy of
// nextest's file, which the step runs nextest with; with none, nextest runs with the repository's file as it is, and
// a value that is no whole number of seconds fails the step before any test runs. The step of each workflow that runs
// nextest is run under bash with a `cargo` that says what it was given, and the copy it names is read as TOML, which
// also holds the repository's file to carry no `[profile.ci]` table of its own, as the copy would then name it twice.
// A few milliseconds under bash.
#[test]
fn the_stop_the_engine_gives_goes_into_a_copy_of_nextests_file_and_with_none_the_file_is_used_as_it_is() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let on = block(&text, "on");
        let dispatch = under(&on, "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        assert!(
            inputs.iter().any(|i| i == "test_stop"),
            "{file}: no input test_stop in {inputs:?}"
        );
    }
    let ci: Vec<String> = (scripts(&workflow("ci.yml")).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("cargo nextest run"))
        .collect();
    assert_eq!(ci.len(), 1, "scripts of ci.yml that run the tests: {}", ci.len());
    for script in [ci[0].clone(), fast_script("filter=$(cat")] {
        let dir = tempfile::tempdir().unwrap();
        let temp = dir.path().join("temp");
        std::fs::create_dir_all(temp.join("names")).unwrap();
        std::fs::write(temp.join("names/filter"), "test(=a)").unwrap();
        std::fs::create_dir_all(dir.path().join(".config")).unwrap();
        let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml");
        std::fs::copy(repository, dir.path().join(".config/nextest.toml")).unwrap();
        let calls = dir.path().join("calls");
        let cargo = dir.path().join("cargo.sh");
        std::fs::write(&cargo, format!("cargo() {{ echo \"$*\" >> '{}'; }}\n", calls.display())).unwrap();
        let run = |stop: &str| {
            std::fs::write(&calls, "").unwrap();
            let env = [
                ("BASH_ENV", cargo.to_str().unwrap()),
                ("RUNNER_TEMP", temp.to_str().unwrap()),
                ("TEST_STOP", stop),
            ];
            let (ok, said) = try_script(&script, dir.path(), &env);
            (ok, said, read(&calls))
        };
        // The config file each call of nextest names.
        let named = |calls: &str| -> Vec<String> {
            calls
                .lines()
                .filter(|call| call.starts_with("nextest run"))
                .map(|call| {
                    let mut words = call.split_whitespace().skip_while(|w| *w != "--config-file");
                    words.nth(1).expect("the call names a config file").to_string()
                })
                .collect()
        };
        let (ok, said, calls) = run("");
        assert!(ok, "{said}");
        assert!(!named(&calls).is_empty(), "nextest was run: {calls}");
        assert!(
            named(&calls).iter().all(|config| config == ".config/nextest.toml"),
            "{calls}"
        );
        let (ok, said, calls) = run("12");
        assert!(ok, "{said}");
        assert!(!named(&calls).is_empty(), "nextest was run: {calls}");
        for config in named(&calls) {
            let config: toml::Table = read(&dir.path().join(&config)).parse().expect("the copy is TOML");
            let profile = &config["profile"]["ci"];
            assert_eq!(profile["slow-timeout"]["period"].as_str(), Some("12s"), "{config}");
            assert_eq!(
                profile["slow-timeout"]["terminate-after"].as_integer(),
                Some(1),
                "{config}"
            );
            assert_eq!(profile["junit"]["path"].as_str(), Some("junit.xml"), "{config}");
        }
        for wrong in ["twelve", "0", "1.5", "-3", "12 s"] {
            let (ok, said, calls) = run(wrong);
            assert!(
                !ok && said.contains("test_stop is not a whole number of seconds"),
                "{wrong}: {said}"
            );
            assert_eq!(calls, "", "{wrong}: no test runs");
        }
    }
}

// What a run uploads for the engine is JUnit, all of it in the one artifact `test-results`: the full workflow's jobs
// each upload theirs in a file named by the job, nextest's of the Rust tests and vitest's of the page's tests, and the
// job `check` makes them one; the fast workflow uploads its own. The job `tree` always uploads a file, so
// that a run of only the design tree has results the engine reads.
#[test]
fn every_test_of_a_run_is_reported_as_junit_in_the_artifact_test_results() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let tests = under(&jobs, "page-tests").join("\n");
    assert!(
        tests.contains("--reporter=junit") && tests.contains("page tests.xml"),
        "{tests}"
    );
    assert!(tests.contains("name: junit-page-tests"), "{tests}");
    assert!(tests.contains("JOB: page tests"), "{tests}");
    let page = under(&jobs, "page").join("\n");
    assert!(
        !page.contains("--reporter=junit") && !page.contains("npm test") && !page.contains("playwright"),
        "the job page runs the page's tests: {page}"
    );
    assert!(
        page.contains("name: junit-page") && page.contains("JOB: page"),
        "{page}"
    );
    let tree = under(&jobs, "tree").join("\n");
    assert!(
        tree.contains("name: junit-tree") && tree.contains("JOB: tree"),
        "{tree}"
    );
    let test = under(&jobs, "test").join("\n");
    assert!(
        test.contains("JOB: test\n")
            && test.contains("path: ${{ runner.temp }}/test.xml")
            && test.contains("name: junit-test"),
        "{test}"
    );
    let check = under(&jobs, "check").join("\n");
    assert!(check.contains("actions/upload-artifact/merge@"), "{check}");
    assert!(
        check.contains("name: test-results") && check.contains("pattern: junit-*"),
        "{check}"
    );
    let fast = workflow("fast.yml");
    assert!(fast.contains("name: test-results"), "fast.yml uploads no test-results");
    assert!(fast.contains("--reporter=junit"), "fast.yml reads no JUnit of the page");
}

/// Where a job of ci.yml names its results (`RESULTS`, in the step that names them) and the path its upload takes.
fn results_and_upload(text: &str, job: &str, artifact: &str) -> (String, String) {
    let jobs = block(text, "jobs");
    let lines = under(&jobs, job);
    let value = |key: &str, after: usize| {
        let line = lines[after..]
            .iter()
            .find(|l| l.trim().starts_with(key))
            .unwrap_or_else(|| panic!("{job}: no {key}"));
        line.trim()[key.len()..].trim().to_string()
    };
    let upload = lines
        .iter()
        .position(|l| l.trim() == format!("name: {artifact}"))
        .unwrap_or_else(|| panic!("{job}: no upload of {artifact}"));
    (value("RESULTS:", 0), value("path:", upload))
}

// The file a job's step `Name the results` writes (`RESULTS`) is the file the job's upload takes. The upload ignores a
// path that holds no file (`if-no-files-found: ignore`), so a job whose two places differ uploads nothing and is read as
// one that reported nothing; and a job whose results stand where a run keeps nothing from an earlier one is the one
// whose results are this run's: each job names theirs in the runner's temporary directory, which GitHub empties as each
// job begins (the variable `RUNNER_TEMP` of GitHub's documented default variables). The same reading of a text whose
// step names the results somewhere else finds the two places differ. Under a millisecond.
#[test]
fn each_job_uploads_the_file_it_names_its_results_in_and_keeps_it_in_the_runners_temporary_directory() {
    let text = workflow("ci.yml");
    let uploads = [
        ("tree", "junit-tree"),
        ("page", "junit-page"),
        ("page-tests", "junit-page-tests"),
        ("test", "junit-test"),
    ];
    for (job, artifact) in uploads {
        let (results, path) = results_and_upload(&text, job, artifact);
        assert_eq!(results, path, "{job}: the file named is not the file uploaded");
        assert!(
            results.starts_with("${{ runner.temp }}/"),
            "{job}: the results are named at {results}, not in the runner's temporary directory"
        );
    }
    let elsewhere = text
        .replace("RESULTS: ${{ runner.temp }}/test", "RESULTS: target/nextest/ci/test")
        .replace("RESULTS: ${{ runner.temp }}/tree.xml", "RESULTS: tree.xml")
        .replace("RESULTS: ${{ runner.temp }}/page tests.xml", "RESULTS: page tests.xml")
        .replace("RESULTS: ${{ runner.temp }}/page.xml", "RESULTS: page.xml");
    for (job, artifact) in uploads {
        let (results, path) = results_and_upload(&elsewhere, job, artifact);
        assert_ne!(
            results, path,
            "{job}: a step that names its results elsewhere is not seen"
        );
    }
}

// The fast workflow runs by hand and by nothing else: it runs on the owner's machine, and a trigger by a push or a pull
// request would run anyone's code there. It has no job named as a check a merge counts, so that a head only it has run
// is not one that may merge; and no concurrency group, since every run of it is a request an agent waits for, which
// another request must not cancel.
#[test]
fn the_fast_workflow_runs_only_by_hand_and_has_no_check_a_merge_waits_for() {
    let text = workflow("fast.yml");
    assert_eq!(children(&block(&text, "on")), ["workflow_dispatch"]);
    let names = children(&block(&text, "jobs"));
    for merge in ["page", "check"] {
        assert!(
            !names.iter().any(|n| n == merge),
            "fast.yml has a job {merge}: {names:?}"
        );
    }
    assert!(
        block(&text, "concurrency").is_empty(),
        "fast.yml has a concurrency group"
    );
}

// A test is named to the fast workflow by the name its results give it, and the workflow selects it by that name as it
// is: a Rust test by nextest's exact name filter, a page test by the exact name vitest lists. It speaks of no
// separator a project's tests might use, and of no setting or tool the engine no longer has.
#[test]
fn the_fast_workflow_selects_tests_by_their_names_as_they_are() {
    let text = workflow("fast.yml");
    assert!(
        text.contains("test(=$n)"),
        "the Rust tests are selected by an exact name"
    );
    for gone in [
        "github.fast",
        "check_before",
        "separators",
        "test_name.rs",
        "wf-agents-before",
        "git grep",
    ] {
        assert!(!text.contains(gone), "fast.yml still speaks of {gone}");
    }
}

/// The one script of a workflow that holds `marker`.
fn script_of(file: &str, marker: &str) -> String {
    let mut found: Vec<String> = (scripts(&workflow(file)).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains(marker))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "scripts of {file} that hold {marker:?}: {}",
        found.len()
    );
    found.remove(0)
}

/// The one script of fast.yml that holds `marker`.
fn fast_script(marker: &str) -> String {
    script_of("fast.yml", marker)
}

/// Runs a script of a workflow under bash in `dir`, with the environment a step is given: whether it ended well, and
/// what it printed, its standard error after its standard output.
fn try_script(script: &str, dir: &Path, env: &[(&str, &str)]) -> (bool, String) {
    let ended = Command::new("bash")
        .arg("-c")
        .arg(script)
        .current_dir(dir)
        .envs(env.iter().copied())
        .output()
        .expect("bash starts");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&ended.stdout),
        String::from_utf8_lossy(&ended.stderr)
    );
    (ended.status.success(), said)
}

/// Runs a script of a workflow as `try_script` does, which must end well, and returns what it printed.
fn run_script(script: &str, dir: &Path, env: &[(&str, &str)]) -> String {
    let (ok, said) = try_script(script, dir, env);
    assert!(ok, "{said}");
    said
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

// Every name given is looked for among the page's tests, whatever its form: `works` is a Rust test's name by its form
// and a top-level `it('works')` of the page's, and a run that looked for it only among the Rust tests left the page's
// test out without a word. A name of the form of a Rust test's is selected among the Rust tests too, and a name of any
// other form only among the page's.
#[test]
fn the_names_given_are_all_looked_for_among_the_pages_tests() {
    let script = fast_script("Named: ");
    let dir = tempfile::tempdir().expect("a directory");
    let out = dir.path().join("output");
    let temp = dir.path().join("temp");
    let run = |tests: &str| {
        std::fs::write(&out, "").expect("the output file");
        let env = [
            ("TESTS", tests),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
        ];
        run_script(&script, dir.path(), &env);
    };
    let names = temp.join("names");

    run("works\nmod::a_row\nsome describe > its title\n");
    assert_eq!(
        read(&names.join("page")),
        "works\nmod::a_row\nsome describe > its title\n"
    );
    assert_eq!(read(&names.join("rust")), "works\nmod::a_row\n");
    assert_eq!(read(&names.join("filter")), "test(=mod::a_row) | test(=works)");
    assert_eq!(read(&out), "rust=true\npage_named=true\n");

    // A name of no Rust test's form goes to the page's tests alone, and the run says it names a test.
    run("some describe > its title\n");
    assert_eq!(read(&names.join("page")), "some describe > its title\n");
    assert_eq!(read(&names.join("rust")), "");
    assert_eq!(read(&out), "rust=false\npage_named=true\n");
    assert!(!temp.join("test-results/none.xml").exists());

    // A run that names nothing reports no test, and says so.
    run("");
    assert_eq!(read(&out), "rust=false\npage_named=false\n");
    assert_eq!(read(&temp.join("test-results/none.xml")), "<testsuites/>\n");
}

// The page's tests named are found in vitest's own list of them: first the Node project's, and only for a name it does
// not have and no Rust test ran, the browser project's, the one time Chromium is installed and started. A name a Rust
// test ran is not looked for among the browser's tests, and the log says so for each, so that a browser test with the
// title of a Rust test that ran, which is not found, is not passed over unsaid. A name a page test could have alone and
// none has is said; one of the form of a Rust test's that no result holds is looked for in the browser's list and left
// to the results, since a Rust test may have it.
#[test]
fn the_pages_tests_are_found_by_the_names_vitest_lists_and_chromium_starts_only_for_a_name_not_found_before() {
    // As a step runs under GitHub: bash with `-e` and `pipefail`.
    let script = format!("set -eo pipefail\n{}", fast_script("vitest list --project unit"));
    let dir = tempfile::tempdir().expect("a directory");
    let client = dir.path().join("client");
    let temp = dir.path().join("temp");
    for d in [&client, &temp.join("names"), &temp.join("test-results")] {
        std::fs::create_dir_all(d).expect("a directory");
    }
    // What vitest lists: each test with the name its results give it and its file, from the root the list is run in.
    let listed = |tests: &[(&str, &str)]| {
        let rows: Vec<String> = (tests.iter())
            .map(|(name, file)| format!(r#"{{"name":"{name}","file":"@ROOT@/{file}"}}"#))
            .collect();
        format!("[{}]", rows.join(","))
    };
    std::fs::write(
        dir.path().join("unit.json"),
        listed(&[("works", "src/a.test.ts"), ("a describe > its title", "src/b.test.ts")]),
    )
    .expect("the list");
    std::fs::write(
        dir.path().join("browser.json"),
        listed(&[("drawn", "src/c.browser.test.tsx")]),
    )
    .expect("the list");
    // `npx` as vitest and playwright answer it, a function that bash reads before the script (`BASH_ENV`): the lists,
    // and each call kept. A list goes into the file `--json=<path>` names, or to the standard output where `--json`
    // names none, as vitest has it (`--json [true/path]`; the real vitest's file is held by client/src/listing.test.ts),
    // and a notice of vitest's own stands in the standard output first, as the probe of run 45002604590 saw it when
    // three lists were read at once (`Port 63315 is in use, trying another one...`). The project named in the file
    // `writes-no-list` gets no file.
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        r#"npx() {
  echo "$*" >> "$STUB_DIR/calls"
  case "$*" in
    *"vitest list --project unit"*) project=unit ;;
    *"vitest list --project browser"*) project=browser ;;
    *) return 0 ;;
  esac
  echo "Port 63315 is in use, trying another one..."
  list=$(sed "s|@ROOT@|$PWD|g" "$STUB_DIR/$project.json")
  to=""
  for arg in "$@"; do
    case "$arg" in --json=*) to=${arg#--json=} ;; esac
  done
  if [ -z "$to" ]; then
    printf '%s\n' "$list"
  elif [ "$(cat "$STUB_DIR/writes-no-list" 2>/dev/null)" != "$project" ]; then
    printf '%s\n' "$list" > "$to"
  fi
}
"#,
    )
    .expect("the stub");
    let names = temp.join("names");
    let out = dir.path().join("output");
    // What the Rust tests' step left in the results: nextest's JUnit, a file with the testcases it names.
    let junit = |names: &[&str]| {
        let cases: String = (names.iter())
            .map(|n| format!("<testcase name=\"{n}\" classname=\"engine\" time=\"0.01\"/>"))
            .collect();
        format!("<testsuites><testsuite name=\"engine\">{cases}</testsuite></testsuites>")
    };
    let try_run = |page: &str, rust: &str, rust_ran: bool, results: &[(&str, &[&str])], no_list: &str| {
        for file in ["calls", "output"] {
            std::fs::write(dir.path().join(file), "").expect("a file");
        }
        for old in std::fs::read_dir(temp.join("test-results")).expect("the results") {
            std::fs::remove_file(old.expect("a file").path()).expect("removed");
        }
        for (file, names) in results {
            std::fs::write(temp.join("test-results").join(file), junit(names)).expect("the results");
        }
        // A run begins with none of the lists of an earlier one, as a job does in a temporary directory of its own.
        for list in ["unit.json", "browser.json"] {
            std::fs::remove_file(names.join(list)).ok();
        }
        std::fs::write(dir.path().join("writes-no-list"), no_list).expect("the project");
        std::fs::write(names.join("page"), page).expect("the names");
        std::fs::write(names.join("rust"), rust).expect("the names");
        let env = [
            ("BASH_ENV", stub.to_str().expect("a path")),
            ("STUB_DIR", dir.path().to_str().expect("a path")),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
            ("RUST", if rust_ran { "true" } else { "false" }),
        ];
        try_script(&script, &client, &env)
    };
    let run = |page: &str, rust: &str, rust_ran: bool, results: &[(&str, &[&str])]| {
        let (ok, said) = try_run(page, rust, rust_ran, results, "");
        assert!(ok, "{said}");
        said
    };
    let calls = || read(&dir.path().join("calls"));

    // Every name is in the Node project: the browser is not started, and a plain name is found like any other.
    let said = run("works\na describe > its title\n", "works\n", true, &[]);
    assert_eq!(
        read(&names.join("found")),
        "works\tsrc/a.test.ts\na describe > its title\tsrc/b.test.ts\n"
    );
    assert_eq!(read(&names.join("files")), "src/a.test.ts\nsrc/b.test.ts\n");
    assert_eq!(read(&names.join("pattern")), "^(a describe its title|works)$\n");
    assert_eq!(read(&out), "page=true\nbrowser=false\n");
    assert_eq!(calls().lines().count(), 1, "{}", calls());
    assert!(!said.contains("No page test"), "{said}");

    // A name the Node project has not: the browser's list is read, after Chromium is installed. What neither has is
    // said where only a page test could have it, and is not said where a Rust test may.
    let said = run(
        "drawn\nmod::a_row\nno such > page\nworks\n",
        "drawn\nmod::a_row\nworks\n",
        true,
        &[],
    );
    let made = calls();
    let (install, list) = (
        made.find("playwright install"),
        made.find("vitest list --project browser"),
    );
    assert!(install.is_some() && install < list, "{made}");
    assert_eq!(read(&names.join("pattern")), "^(drawn|works)$\n");
    assert_eq!(read(&names.join("files")), "src/a.test.ts\nsrc/c.browser.test.tsx\n");
    assert_eq!(read(&out), "page=true\nbrowser=true\n");
    assert!(said.contains("No page test is named: no such > page"), "{said}");
    assert!(
        !said.contains("named: mod::a_row") && !said.contains("named: drawn"),
        "{said}"
    );

    // The names of Rust tests that ran, in the results of the run that made them and of the one that made the units
    // that did not compile before, are not looked for among the page's tests of the browser: no Chromium is installed,
    // no list of the browser's is read, and the log says, for each, that it was taken as a Rust test's.
    let said = run(
        "mod::a_row\nother::b\n",
        "mod::a_row\nother::b\n",
        true,
        &[("rust.xml", &["mod::a_row"]), ("rust-1.xml", &["other::b"])],
    );
    assert_eq!(calls().lines().count(), 1, "{}", calls());
    assert_eq!(read(&names.join("found")), "");
    assert_eq!(read(&out), "page=false\nbrowser=false\n");
    for n in ["mod::a_row", "other::b"] {
        let line = format!("Taken as a Rust test's, not looked for among the browser's tests: {n}\n");
        assert!(said.contains(&line), "{said}");
    }
    assert!(!said.contains("No page test"), "{said}");

    // A name of the form of a Rust test's that no result holds is looked for among the browser's tests, as before, and
    // is neither said to be taken as a Rust test's nor said to be no page test's; the name a result holds is said.
    let said = run(
        "mod::a_row\nother::b\n",
        "mod::a_row\nother::b\n",
        true,
        &[("rust.xml", &["other::b"])],
    );
    assert!(calls().contains("playwright install"), "{}", calls());
    assert!(calls().contains("vitest list --project browser"), "{}", calls());
    assert!(
        said.contains("Rust test's, not looked for among the browser's tests: other::b\n"),
        "{said}"
    );
    assert!(
        !said.contains("tests: mod::a_row") && !said.contains("No page test"),
        "{said}"
    );

    // A name in the Node project's list that a Rust test ran is found there as before, and is not said to be taken as
    // a Rust test's: it was looked for.
    let said = run("works\n", "works\n", true, &[("rust.xml", &["works"])]);
    assert_eq!(calls().lines().count(), 1, "{}", calls());
    assert_eq!(read(&names.join("found")), "works\tsrc/a.test.ts\n");
    assert!(!said.contains("Taken as"), "{said}");

    // A browser test named beside a Rust test that ran is found, and the Rust name, which the browser's list has too,
    // is not looked for there: only the browser test is found, and the Rust name is said to be taken as a Rust test's.
    std::fs::write(
        dir.path().join("browser.json"),
        listed(&[
            ("drawn", "src/c.browser.test.tsx"),
            ("mod::a_row", "src/d.browser.test.tsx"),
        ]),
    )
    .expect("the list");
    let said = run(
        "drawn\nmod::a_row\n",
        "drawn\nmod::a_row\n",
        true,
        &[("rust.xml", &["mod::a_row"])],
    );
    assert!(calls().contains("vitest list --project browser"), "{}", calls());
    assert_eq!(read(&names.join("found")), "drawn\tsrc/c.browser.test.tsx\n");
    assert_eq!(read(&out), "page=true\nbrowser=true\n");
    assert!(
        said.contains("Taken as a Rust test's, not looked for among the browser's tests: mod::a_row\n"),
        "{said}"
    );
    assert!(!said.contains("tests: drawn"), "{said}");
    std::fs::write(
        dir.path().join("browser.json"),
        listed(&[("drawn", "src/c.browser.test.tsx")]),
    )
    .expect("the list");

    // Nothing found and no Rust test selected: no test is reported.
    let said = run("no such > page\n", "", false, &[]);
    assert_eq!(read(&out), "page=false\nbrowser=false\n");
    assert!(said.contains("No page test is named: no such > page"), "{said}");
    assert_eq!(read(&temp.join("test-results/none.xml")), "<testsuites/>\n");

    // The notice vitest's own prints stands in the log and in no list, and a list vitest wrote no file for fails the
    // step with a sentence that names the project, the Node project's before the browser's.
    let said = run("works\n", "", false, &[]);
    assert!(
        said.contains("Port 63315 is in use"),
        "the log keeps what vitest printed: {said}"
    );
    let (ok, said) = try_run("drawn\n", "", false, &[], "browser");
    assert!(
        !ok && said.contains("vitest wrote no list of the browser project's tests"),
        "{said}"
    );
    let (ok, said) = try_run("works\n", "", false, &[], "unit");
    assert!(
        !ok && said.contains("vitest wrote no list of the unit project's tests"),
        "{said}"
    );
}

// What `check` prints of a job that did not pass is that job's own log; the engine reads each failed job's log
// itself. The log of a job holds the escapes that colour cargo's output, and gh gives no answer that holds any unless
// told to: the first time a job was red, `check` printed gh's refusal in place of each log, and the agent would have
// been told that the lint and a job of the tests failed and nothing of which test or which line.
#[test]
fn check_reads_the_logs_of_the_other_jobs_with_the_escapes_that_colour_them() {
    let text = workflow("ci.yml");
    let check = under(&block(&text, "jobs"), "check").join("\n");
    let reads: Vec<&str> = (check.lines())
        .filter(|l| l.contains("gh api") && l.contains("/logs"))
        .collect();
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert!(reads[0].contains("gh api --allow-escape-sequences "), "{reads:?}");
}

/// The jobs of ci.yml that name their results, by what each does with them.
#[derive(Clone, Copy, Debug)]
enum Names {
    /// The Rust tests: nextest's results are moved to their name.
    Moves,
    /// The page's tests: vitest writes them there.
    Writes,
    /// The page's other checks: results only where a step failed.
    Fails,
    /// The design tree's checks: a suite of the job's name, with an error where a step failed.
    Tree,
}

/// The script of ci.yml that names the results of a job of this kind and says a step of it that failed.
fn naming_script(kind: Names) -> String {
    let found: Vec<String> = (scripts(&workflow("ci.yml")).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("of the job failed"))
        .filter(|script| {
            let (moves, tree, tested) = (
                script.contains(r#"mv "$junit" "$RESULTS""#),
                script.contains(r#"<testsuite name="%s"/>"#),
                script.contains("TESTED"),
            );
            match kind {
                Names::Moves => moves,
                Names::Tree => tree,
                Names::Writes => tested && !moves,
                Names::Fails => !moves && !tree && !tested,
            }
        })
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that name a job's results: {kind:?}");
    found.into_iter().next().expect("one")
}

// A job of tests writes its results in a file named by it, and says in it a step of its own that failed as a
// testsuite of the job's name with an error naming the step, as a unit not built is: where its tests failed and wrote
// their results, nothing is added; where a step before or beside them failed, it is named, whether the tests wrote
// their results or not; where the tests' own step failed and wrote nothing, it is named. So the check before a merge
// tells a job red for something else than its tests from one whose tests failed. Run under bash: a few milliseconds.
#[test]
fn a_job_of_tests_names_its_results_by_itself_and_says_a_step_of_its_own_that_failed() {
    let (test, page) = (naming_script(Names::Moves), naming_script(Names::Writes));
    let junit =
        r#"<testsuites><testsuite name="carry"><testcase name="t"><failure/></testcase></testsuite></testsuites>"#;
    let steps = |failed: Option<&str>| {
        ["Check out the commit", "Check the version of nextest", "Build the page"]
            .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
            .join("\n")
    };
    let job = "test";
    for (failed, tested, written, says) in [
        (None, "failure", true, None),
        (
            Some("Check the version of nextest"),
            "skipped",
            false,
            Some("Check the version of nextest"),
        ),
        (Some("Build the page"), "skipped", false, Some("Build the page")),
        (None, "failure", false, Some("Test")),
    ] {
        let dir = tempfile::tempdir().unwrap();
        if written {
            std::fs::create_dir_all(dir.path().join("target/nextest/ci")).unwrap();
            std::fs::write(dir.path().join("target/nextest/ci/junit.xml"), junit).unwrap();
        }
        let results = dir.path().join("temp").join(format!("{job}.xml"));
        // The runner's temporary directory is there when a job begins.
        std::fs::create_dir_all(results.parent().unwrap()).unwrap();
        let env = [
            ("JOB", job),
            ("RESULTS", results.to_str().unwrap()),
            ("TESTED", &format!("{tested} Test")),
            ("STEPS", &steps(failed)),
        ];
        run_script(&test, dir.path(), &env);
        let named = read(&results);
        assert_eq!(named.contains("<failure/>"), written, "{named}");
        let error = says.map(|step| {
            format!(r#"<testsuite name="{job}"><error message="the step {step} of the job failed"/></testsuite>"#)
        });
        assert_eq!(named.contains("<error"), error.is_some(), "{named}");
        if let Some(error) = error {
            assert!(named.contains(&error), "{named}");
        }
    }
    // The results of an earlier run, which `target/` keeps between runs, are never taken for this run's: where a step
    // before the tests failed, and the tests did not run, the results hold the error naming that step, and nothing of
    // what was left (a `junit.xml` a cancelled run did not move, say).
    let stale =
        r#"<testsuites><testsuite name="carry"><testcase name="left_by_an_earlier_run"/></testsuite></testsuites>"#;
    let left = |dir: &Path| {
        std::fs::create_dir_all(dir.join("target/nextest/ci")).unwrap();
        std::fs::write(dir.join("target/nextest/ci/junit.xml"), stale).unwrap();
    };
    let said_by = |dir: &Path, tested: &str, failed: Option<&str>| {
        let results = dir.join("temp").join(format!("{job}.xml"));
        std::fs::create_dir_all(results.parent().unwrap()).unwrap();
        let env = [
            ("JOB", job),
            ("RESULTS", results.to_str().unwrap()),
            ("TESTED", tested),
            ("STEPS", &steps(failed)),
        ];
        run_script(&test, dir, &env);
        read(&results)
    };
    let error = |step: &str| {
        format!(r#"<testsuite name="{job}"><error message="the step {step} of the job failed"/></testsuite>"#)
    };
    // A step before the tests failed.
    let dir = tempfile::tempdir().unwrap();
    left(dir.path());
    let named = said_by(dir.path(), "skipped Test", Some("Build the page"));
    assert!(
        named.contains(&error("Build the page")) && !named.contains("left_by_an_earlier_run"),
        "{named}"
    );
    // The page's tests: the tests failed and vitest wrote their results, which is all the file holds; the tests step
    // failed and wrote nothing, or a step before it failed, which is said in a file of the job's own.
    let steps = |failed: Option<&str>| {
        [
            "Check out the commit",
            "Install the page's dependencies",
            "Chromium for the page's browser tests",
        ]
        .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
        .join("\n")
    };
    let vitest = r#"<testsuites><testsuite name="src/a.test.ts"><testcase name="a"><failure/></testcase></testsuite></testsuites>"#;
    for (tested, written, failed, says) in [
        ("failure Test the page", true, None, None),
        ("failure Test the page", false, None, Some("Test the page")),
        (
            "skipped Test the page",
            false,
            Some("Chromium for the page's browser tests"),
            Some("Chromium for the page's browser tests"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("page tests.xml");
        if written {
            std::fs::write(&file, vitest).unwrap();
        }
        let results = file.display().to_string();
        let env = [
            ("JOB", "page tests"),
            ("RESULTS", results.as_str()),
            ("TESTED", tested),
            ("STEPS", &steps(failed)),
        ];
        run_script(&page, dir.path(), &env);
        let named = read(&file);
        assert_eq!(named.contains("<failure/>"), written, "{named}");
        let error = says.map(|step| {
            format!(r#"<testsuite name="page tests"><error message="the step {step} of the job failed"/></testsuite>"#)
        });
        assert_eq!(named.contains("<error"), error.is_some(), "{named}");
        if let Some(error) = error {
            assert!(named.contains(&error), "{named}");
        }
    }
}

// The jobs that run no tests of their own name their results by what they found. `page` writes results only where a
// step of its own failed, which it says as a suite of its name with an error naming the step. `tree` always writes a
// file, so that a run of only the design tree has results the engine reads: a suite of its name with no test in it where
// its steps passed, and an error naming the first step that failed where one did, which the engine reads as a unit not
// built and not as a test that failed, which it would run again by name. Run under bash: a few milliseconds.
#[test]
fn the_jobs_that_run_no_tests_say_a_step_that_failed_and_the_tree_job_always_has_results() {
    let (page, tree) = (naming_script(Names::Fails), naming_script(Names::Tree));
    let steps = |failed: Option<&str>| {
        [
            "Check out the commit",
            "Citations of the documents",
            "Test the citations' check",
        ]
        .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
        .join("\n")
    };
    let named = |script: &str, job: &str, failed: Option<&str>| {
        let dir = tempfile::tempdir().unwrap();
        // The runner's temporary directory is there when a job begins, and holds nothing of an earlier run's.
        let file = dir.path().join("temp").join(format!("{job}.xml"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let results = file.display().to_string();
        let env = [("JOB", job), ("RESULTS", results.as_str()), ("STEPS", &steps(failed))];
        run_script(script, dir.path(), &env);
        file.exists().then(|| read(&file))
    };
    assert_eq!(
        named(&tree, "tree", None).as_deref(),
        Some("<testsuites><testsuite name=\"tree\"/></testsuites>\n"),
        "the tree job's steps passed"
    );
    for failed in [
        "Check out the commit",
        "Citations of the documents",
        "Test the citations' check",
    ] {
        let error = format!(
            "<testsuites><testsuite name=\"tree\"><error message=\"the step {failed} of the job failed\"/></testsuite></testsuites>\n"
        );
        assert_eq!(named(&tree, "tree", Some(failed)), Some(error.clone()), "{failed}");
        assert_eq!(
            named(&page, "page", Some(failed)),
            Some(error.replace("\"tree\"", "\"page\"")),
            "{failed}"
        );
    }
    assert_eq!(
        named(&page, "page", None),
        None,
        "the page's steps passed: nothing to say"
    );
}

// The build of the tests of a job fails, and `target/` holds a `junit.xml` that an earlier run left (a cancelled run's,
// which its `Name the results` did not move): the tests step takes it away as it begins, so that the results the job
// names hold the error naming `Test` and nothing of the earlier run. The step of ci.yml that runs the tests is run
// with a `cargo` that builds nothing and exits 101, as a build that fails does. A few milliseconds under bash.
#[test]
fn a_build_of_the_tests_that_fails_leaves_no_results_of_an_earlier_run_to_be_uploaded() {
    let tests: Vec<String> = (scripts(&workflow("ci.yml")).into_iter())
        .map(|(_, script)| script)
        .filter(|script| script.contains("cargo nextest run"))
        .collect();
    assert_eq!(tests.len(), 1, "scripts of ci.yml that run the tests: {}", tests.len());
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("target/nextest/ci")).unwrap();
    std::fs::write(
        dir.path().join("target/nextest/ci/junit.xml"),
        r#"<testsuites><testsuite name="carry"><testcase name="left_by_an_earlier_run"/></testsuite></testsuites>"#,
    )
    .unwrap();
    let cargo = dir.path().join("cargo.sh");
    std::fs::write(&cargo, "cargo() { return 101; }\n").unwrap();
    let env = [("BASH_ENV", cargo.to_str().unwrap())];
    let (ok, said) = try_script(&tests[0], dir.path(), &env);
    assert!(!ok, "the build fails the step: {said}");
    let job = "test";
    let results = dir.path().join("temp").join(format!("{job}.xml"));
    std::fs::create_dir_all(results.parent().unwrap()).unwrap();
    let steps = ["Check out the commit", "Check the version of nextest", "Build the page"]
        .map(|step| format!("success {step}"))
        .join("\n");
    let env = [
        ("JOB", job),
        ("RESULTS", results.to_str().unwrap()),
        ("TESTED", "failure Test"),
        ("STEPS", steps.as_str()),
    ];
    run_script(&naming_script(Names::Moves), dir.path(), &env);
    let named = read(&results);
    assert!(
        named.contains(&format!(
            r#"<testsuite name="{job}"><error message="the step Test of the job failed"/></testsuite>"#
        )) && !named.contains("left_by_an_earlier_run"),
        "{named}"
    );
}

// The build workflow makes the program the owner installs, for macOS on arm64, on each push to `main` and on nothing
// else: a push is the only way a build of main's head comes to be, and a trigger by a pull request would build anyone's
// code. A run still going when the next push comes is cancelled, so that the head's is the one that is not. Its one job
// runs on GitHub's own macOS machine, of a label that is arm64 (the labels of macOS 13 and earlier, and those ending in
// `-intel` or `-large`, are x86_64), and not on the owner's build machine, which is Linux. Under a millisecond alone; no
// other test holds that the file says so.
#[test]
fn the_build_workflow_runs_on_each_push_to_main_on_a_hosted_macos_arm64_machine() {
    let text = workflow("build.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["push"]);
    let branches: Vec<&str> = (under(&on, "push").iter())
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(branches, ["main"], "the branches of push");
    let concurrency = block(&text, "concurrency");
    assert!(
        concurrency.iter().any(|l| l.trim() == "cancel-in-progress: true"),
        "a run still going is cancelled by the next push: {concurrency:?}"
    );
    let jobs = block(&text, "jobs");
    assert_eq!(children(&jobs), ["build"]);
    let labels: Vec<&str> = (jobs.iter())
        .filter_map(|l| l.trim().strip_prefix("runs-on:"))
        .map(str::trim)
        .collect();
    assert_eq!(labels.len(), 1, "the machines of the jobs: {labels:?}");
    let label = labels[0];
    assert!(!label.contains("self-hosted"), "the owner's machine runs it: {label}");
    let version: u32 = (label.strip_prefix("macos-"))
        .and_then(|rest| rest.parse().ok())
        .unwrap_or_else(|| panic!("{label} is no hosted arm64 macOS label of the form macos-<number>"));
    assert!(version >= 14, "{label} is x86_64");
    // It reads the repository and writes nothing of it.
    let permissions = block(&text, "permissions");
    assert_eq!(
        permissions.iter().map(|l| l.trim()).collect::<Vec<_>>(),
        ["contents: read"]
    );
}

// Every action the build workflow uses is named by the 40 hex digits of a commit, as the other workflows name theirs,
// so that a tag moved in an action's repository does not change what runs. Under a millisecond alone.
#[test]
fn every_action_of_the_build_workflow_is_pinned_by_a_commit() {
    let text = workflow("build.yml");
    let uses: Vec<&str> = (text.lines())
        .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses:"))
        .map(str::trim)
        .collect();
    assert!(uses.len() >= 3, "only {} actions found: {uses:?}", uses.len());
    for used in uses {
        let digest = used
            .split_whitespace()
            .next()
            .and_then(|u| u.rsplit_once('@'))
            .map(|(_, d)| d);
        assert!(
            digest.is_some_and(|d| d.len() == 40 && d.bytes().all(|b| b.is_ascii_hexdigit())),
            "{used} is not pinned by a commit"
        );
    }
}

// The step that checks the program names the commit fails for a program that says another, or none, or the commit
// anywhere but where `--version` puts the one it was built from, and passes for the one it was given: a program built
// from another source than the run is for is then never kept as that run's artifact. The step is run under bash in a
// directory that holds a program standing in for the built one, which prints what each case says. A few milliseconds.
#[test]
fn the_build_step_that_checks_the_program_fails_for_a_program_that_names_another_commit() {
    use std::os::unix::fs::PermissionsExt;
    let script = script_of("build.yml", "--version");
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let env = [("WF_BUILD_COMMIT", commit)];
    for (says, passes) in [
        (format!("wf-agents 0.1.0 ({commit})"), true),
        (
            "wf-agents 0.1.0 (fedcba9876543210fedcba9876543210fedcba98)".to_string(),
            false,
        ),
        ("wf-agents 0.1.0 (unknown)".to_string(), false),
        // The commit before a longer one that starts with it.
        (format!("wf-agents 0.1.0 ({commit}0)"), false),
        // The commit named where the built one is not.
        (format!("wf-agents {commit} (unknown)"), false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("target/release/wf-agents");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, format!("#!/bin/sh\necho '{says}'\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (ok, said) = try_script(&script, dir.path(), &env);
        assert_eq!(ok, passes, "a program that says {says:?}: {said}");
        if !passes {
            assert!(
                said.contains(commit) && said.contains(&says),
                "the step says what differs: {said}"
            );
        }
    }
}

// An install takes the artifact the build workflow names for the commit, and the guide says how: the guide and the
// workflow must name it the same way, or an install looks for what is never made. Under a millisecond alone.
#[test]
fn the_install_guide_names_the_artifact_and_the_workflow_the_build_makes() {
    let name = "wf-agents-macos-arm64-";
    let built = workflow("build.yml");
    assert!(
        built.contains(&format!("name: {name}${{{{ github.sha }}}}")),
        "build.yml does not name its artifact {name}<commit>"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/installing.md");
    let guide = read(&path);
    for held in [name, "build.yml", "git rev-parse origin/main", "gh run download"] {
        assert!(guide.contains(held), "docs/installing.md does not hold {held:?}");
    }
}

// A part of a script that no green run reaches is run for the first time when something has failed. The first time a
// job was red, the step of `check` that copies the failed jobs' logs ended in a syntax error of its last lines, where
// an apostrophe inside `${names:-...}` began a quoted string: `check` was red, but by the shell's error and without the
// line that names the jobs. So bash is given every script of the workflows to parse, which reads all of one and runs
// none of it; each with the number of scripts it has, so that a reading that finds fewer is seen.
#[test]
fn every_script_of_the_workflows_parses() {
    let counts = [
        ("ci.yml", 6),
        ("fast.yml", 6),
        ("measure.yml", 3),
        ("build.yml", 4),
        ("work-builds.yml", 6),
    ];
    for (file, least) in counts {
        let found = scripts(&workflow(file));
        assert!(found.len() >= least, "{file}: only {} scripts found", found.len());
        // The script this test was written for is among them.
        let gathers = found.iter().any(|(_, script)| script.contains("Did not pass:"));
        assert!(
            gathers || file != "ci.yml",
            "{file}: the script of check that gathers is not found"
        );
        for (line, script) in found {
            let mut bash = Command::new("bash")
                .arg("-n")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .expect("bash starts");
            let mut stdin = bash.stdin.take().expect("its input is piped");
            stdin.write_all(script.as_bytes()).expect("the script is written");
            drop(stdin);
            let ended = bash.wait_with_output().expect("bash ends");
            let said = String::from_utf8_lossy(&ended.stderr);
            assert!(ended.status.success(), "{file}:{line}: {said}");
        }
    }
}

/// A repository of two commits, as the measure workflow's job has it checked out at the commit it times: the commit the
/// work began from, with the measurement `seen`, and the work's, which changes the file `version` the measurements write
/// and adds the measurement `added`. Both write the `version` of the checkout they run in to a file of the runner's
/// temporary directory named as they are, so that what is written says in which checkout each timing ran.
fn two_commits(dir: &Path) -> (PathBuf, String, String) {
    std::fs::create_dir_all(dir.join("measure")).expect("a directory");
    let git = |args: &[&str]| {
        let ended = Command::new("git")
            .args(["-c", "user.name=Someone", "-c", "user.email=someone@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(dir)
            .output()
            .expect("git starts");
        let said = String::from_utf8_lossy(&ended.stderr);
        assert!(ended.status.success(), "git {args:?}: {said}");
        String::from_utf8_lossy(&ended.stdout).trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    let writes = |name: &str| format!("cat version >> \"$RUNNER_TEMP/{name}\"\n");
    std::fs::write(dir.join("measure/seen"), writes("seen")).expect("a measurement");
    std::fs::write(dir.join("version"), "base\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Base"]);
    let base = git(&["rev-parse", "HEAD"]);
    std::fs::write(dir.join("measure/added"), writes("added")).expect("a measurement");
    std::fs::write(dir.join("version"), "candidate\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Candidate"]);
    let candidate = git(&["rev-parse", "HEAD"]);
    (dir.to_path_buf(), base, candidate)
}

// The step that times the measurements, run as GitHub runs it on a repository of two commits, with the clock as a
// function that gives every timing a duration of the test's choosing. Each name is timed in the three checkouts, in
// pairs whose order rotates, by the work's own file of that name in each checkout, so that a measurement the work adds is
// timed in the checkout that lacks it; and it writes the suites the engine reads, each side's timings in the order they
// were made and each side's median, which is computed here again from the durations and the order, apart from the shell,
// for an even number of pairs and an odd one, the workflow's own. The step that checks the results are whole passes on
// them, and is red for a timing lost and for one that is not above zero. About half a second alone (twenty-four and
// thirty timings of a script that does nothing, two checkouts, and a lock): the only run of the workflow's shell before
// it is on main, where the first run of a script that no test has run would otherwise be an agent's.
#[test]
fn the_measure_workflow_times_each_name_in_three_checkouts_and_reports_the_suites_the_engine_reads() {
    let timing = script_of("measure.yml", "flock 9");
    let whole = script_of("measure.yml", "timings for");
    let dir = tempfile::tempdir().expect("a directory");
    let (work, base, candidate) = two_commits(&dir.path().join("work"));
    let home = dir.path().join("home");
    std::fs::create_dir_all(&home).expect("a directory");
    // The time of day, as a function that bash reads before the script (`BASH_ENV`): each timing begins a hundred
    // seconds after the one before it, and ends the number of seconds that the file `durations` has on its line.
    let clock = dir.path().join("clock.sh");
    std::fs::write(
        &clock,
        r#"date() {
  local n j d
  n=$(cat "$RUNNER_TEMP/clock" 2>/dev/null || echo 0)
  echo $((n + 1)) > "$RUNNER_TEMP/clock"
  j=$((n / 2))
  if [ $((n % 2)) -eq 0 ]; then
    echo "$((j * 100)).000000000"
  else
    d=$(sed -n "$((j + 1))p" "$RUNNER_TEMP/durations")
    echo "$((j * 100 + d)).000000000"
  fi
}
"#,
    )
    .expect("the clock");
    // The first of the two names is a measurement the work's base has too, the second one the work adds.
    let names = ["seen", "added"];
    // Which side each timing of a name was, counting from the first: the sides rotate by a place each pair.
    let sides = ["base", "twin", "candidate"];
    let side_of = |p: usize| sides[(p / 3 + p % 3) % 3];
    for pairs in [4usize, 5] {
        let temp = dir.path().join(format!("temp-{pairs}"));
        let count = pairs.to_string();
        std::fs::create_dir_all(&temp).expect("a directory");
        let durations: Vec<usize> = (0..names.len() * pairs * 3).map(|j| (j * 7) % 11 + 1).collect();
        let lines: String = durations.iter().map(|d| format!("{d}\n")).collect();
        std::fs::write(temp.join("durations"), lines).expect("the durations");
        let env = [
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_WORKSPACE", work.to_str().expect("a path")),
            ("HOME", home.to_str().expect("a path")),
            ("PAIRS", count.as_str()),
            ("COMMIT", candidate.as_str()),
            ("BASE", base.as_str()),
            ("MEASURE", "seen\nadded\n"),
            ("BASH_ENV", clock.to_str().expect("a path")),
        ];
        run_script(&timing, &work, &env);

        let mut expected = String::from("<testsuites>\n");
        let mut medians = String::new();
        for side in sides {
            expected += &format!("  <testsuite name=\"{side}\">\n");
            medians += &format!("  <testsuite name=\"median {side}\">\n");
            for (n, name) in names.iter().enumerate() {
                let mut of_side: Vec<usize> = Vec::new();
                for p in (0..pairs * 3).filter(|p| side_of(*p) == side) {
                    let d = durations[n * pairs * 3 + p];
                    expected += &format!("    <testcase name=\"{name}\" time=\"{d}.000000\"/>\n");
                    of_side.push(d);
                }
                of_side.sort();
                let middle = of_side.len() / 2;
                let median = if of_side.len() % 2 == 1 {
                    of_side[middle] as f64
                } else {
                    (of_side[middle - 1] + of_side[middle]) as f64 / 2.0
                };
                medians += &format!("    <testcase name=\"{name}\" time=\"{median:.6}\"/>\n");
            }
            expected += "  </testsuite>\n";
            medians += "  </testsuite>\n";
        }
        expected += &medians;
        expected += "</testsuites>\n";
        let results = temp.join("measurement/xml/measure.xml");
        assert_eq!(read(&results), expected, "{pairs} pairs");

        // The checkout each timing ran in: the base's and its twin's hold the version of the commit the work began from.
        let ran_in: String = (0..pairs * 3)
            .map(|p| {
                if side_of(p) == "candidate" {
                    "candidate\n"
                } else {
                    "base\n"
                }
            })
            .collect();
        for name in names {
            assert_eq!(read(&temp.join(name)), ran_in, "{name}, {pairs} pairs");
        }

        // The results are whole; one timing lost, or one that is not above zero, is not.
        let env = [
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("PAIRS", count.as_str()),
        ];
        run_script(&whole, &work, &env);
        let kept: Vec<&str> = expected.lines().collect();
        let timing_of = |name: &str| {
            kept.iter()
                .position(|l| l.contains(&format!("<testcase name=\"{name}\"")))
        };
        let mut lost = kept.clone();
        lost.remove(timing_of("added").expect("a timing of the second name"));
        std::fs::write(&results, lost.join("\n") + "\n").expect("the results");
        let (ok, said) = try_script(&whole, &work, &env);
        let total = names.len() * (3 * pairs + 3);
        let wrong = format!("{} timings for {} measurements, not {total}", total - 1, names.len());
        assert!(!ok && said.contains(&wrong), "{said}");
        let mut zero = kept.clone();
        zero[timing_of("seen").expect("a timing of the first name")] =
            "    <testcase name=\"seen\" time=\"0.000000\"/>";
        std::fs::write(&results, zero.join("\n") + "\n").expect("the results");
        let (ok, said) = try_script(&whole, &work, &env);
        assert!(!ok && said.contains("a timing is not above zero"), "{said}");
    }
}

// What the step that times the measurements refuses before it times anything: a name that is no measurement of the
// commit, one the shell would read as more than a name, no name at all, and a base that is no commit. Each says why in
// its own words, and none leaves a checkout of the base behind. Milliseconds alone; the refusals of the one script,
// which the test above does not reach.
#[test]
fn the_measure_workflow_times_nothing_for_a_name_that_is_no_measurement_or_a_base_that_is_no_commit() {
    let timing = script_of("measure.yml", "flock 9");
    let dir = tempfile::tempdir().expect("a directory");
    let (work, base, candidate) = two_commits(&dir.path().join("work"));
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(&temp).expect("a directory");
    let refused = |measure: &str, base: &str| {
        let env = [
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_WORKSPACE", work.to_str().expect("a path")),
            ("HOME", dir.path().to_str().expect("a path")),
            ("PAIRS", "1"),
            ("COMMIT", candidate.as_str()),
            ("BASE", base),
            ("MEASURE", measure),
        ];
        let (ok, said) = try_script(&timing, &work, &env);
        assert!(!ok, "{measure:?}: {said}");
        said
    };
    assert!(refused("nothere\n", &base).contains("no measurement is named nothere"));
    assert!(refused("a;b\n", &base).contains("a;b is not the name of a measurement"));
    assert!(refused("\n  \n", &base).contains("no measurement is named"));
    assert!(refused("seen\n", "0123abc").contains("0123abc is no commit of this repository"));
    assert!(!temp.join("base").exists() && !temp.join("twin").exists());
}

// ---- The groups of the nightly tests (`.config/nightly.toml`, read by `.config/nightly_groups.py`) ----
//
// The full workflow's steps that read the groups cannot be tried on GitHub before they merge (the check runs main's
// file), so each is run here under bash as a step runs, with the flags GitHub gives it, on made files and a stand-in for
// the one program it calls that costs a build (`cargo`). The script's own cases are in `.config/nightly_groups_test.py`,
// which a test below runs; both need a python with `tomllib`.

/// The repository's root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A step's script with the flags GitHub runs a step with (bash with `-e` and `pipefail`).
fn as_a_step(script: &str) -> String {
    format!("set -eo pipefail\n{script}")
}

/// A directory with the groups' script as the repository has it and the file `groups`, which names `a` and `b`.
fn with_groups(groups: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".config")).unwrap();
    std::fs::copy(
        root().join(".config/nightly_groups.py"),
        dir.path().join(".config/nightly_groups.py"),
    )
    .unwrap();
    std::fs::write(dir.path().join(".config/nightly.toml"), groups).unwrap();
    dir
}

const GROUPS: &str = r#"
[group.a]
why = "A group of Rust tests."
paths = ["crates/a/"]
rust = ["test(=slow)", "test(=slower)"]

[group.b]
why = "A group of page tests."
paths = ["client/"]
page = ["src/b.browser.test.tsx"]
"#;

// The nightly workflow is what the engine reads as the project's nightly runs: its own file, run on a schedule and by hand
// and on nothing else, with one job that calls the full workflow so that every test runs, and declared in the project's
// declaration beside, and apart from, the full workflow, whose runs by hand are the check before a merge.
#[test]
fn the_nightly_workflow_runs_on_a_schedule_and_calls_the_full_one_with_every_group() {
    let text = workflow("nightly.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["schedule", "workflow_dispatch"]);
    let cron: Vec<&str> = (under(&on, "schedule").iter())
        .filter_map(|l| l.trim().strip_prefix("- cron:"))
        .collect();
    assert_eq!(cron.len(), 1, "one schedule: {cron:?}");
    let jobs = block(&text, "jobs");
    assert_eq!(children(&jobs), ["ci"]);
    let ci = under(&jobs, "ci");
    let wants = ["    uses: ./.github/workflows/ci.yml", "      nightly: true"];
    for want in wants {
        assert!(ci.contains(&want), "the job ci lacks {want:?}: {ci:?}");
    }
    // The called workflow's `check` reads the logs of the run's jobs, which it may not do with less than this.
    let permissions = block(&text, "permissions");
    assert!(permissions.contains(&"  actions: read"), "{permissions:?}");

    let full = workflow("ci.yml");
    let called = under(&block(&full, "on"), "workflow_call");
    assert!(
        called.contains(&"        type: boolean") && called.contains(&"      nightly:"),
        "ci.yml takes no input `nightly` that is a boolean: {called:?}"
    );

    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let ci = &declaration["ci"];
    let names = |workflows: &toml::Value| -> Vec<String> {
        workflows
            .as_array()
            .expect("a list")
            .iter()
            .map(|w| w.as_str().expect("a name").to_string())
            .collect()
    };
    assert_eq!(names(&ci["nightly"]["workflows"]), ["nightly.yml"]);
    assert!(
        names(&ci["full"]["workflows"]).iter().all(|w| w != "nightly.yml"),
        "the full workflow is not the nightly one"
    );
    assert!(root().join(".github/workflows/nightly.yml").is_file());
}

// A change that touches no group's files leaves its tests out of the run, the nightly run leaves none out, a change that
// GitHub does not answer for touches every group, and a file of groups that cannot be read stops the run instead of
// leaving no group out. This is the step's own work (which answer it reads, where it writes, how it ends); which groups
// a change touches is the script's, and its cases are those of `.config/nightly_groups_test.py`. The step is run on a
// file of groups made here, with the repository's script, and the change as GitHub lists it.
#[test]
fn scope_leaves_out_the_groups_a_change_does_not_touch_and_none_in_the_nightly_run() {
    let step = script_of("ci.yml", "nightly_groups.py skip");
    let outputs = |nightly: &str, files: Option<&str>, groups: Option<&str>| {
        let dir = with_groups(GROUPS);
        if groups.is_none() {
            std::fs::remove_file(dir.path().join(".config/nightly.toml")).unwrap();
        }
        if let Some(files) = files {
            std::fs::write(dir.path().join("compare.json"), files).unwrap();
        }
        let out = dir.path().join("output");
        let env = [
            ("NIGHTLY", nightly),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("GITHUB_OUTPUT", out.to_str().unwrap()),
        ];
        let (ok, said) = try_script(&as_a_step(&step), dir.path(), &env);
        (ok, said, if out.exists() { read(&out) } else { String::new() })
    };
    let listed = |names: &[&str]| {
        let files: Vec<String> = names.iter().map(|n| format!(r#"{{"filename":"{n}"}}"#)).collect();
        format!(r#"{{"files":[{}]}}"#, files.join(","))
    };
    let rust = "rust_skip=not ((test(=slow)) | (test(=slower)))\n";
    let page = "page_skip=[\"src/b.browser.test.tsx\"]\n";

    let (ok, said, out) = outputs("", Some(&listed(&["docs/a.md"])), Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(out, format!("{rust}{page}"), "a change that touches no group");
    let (ok, said, out) = outputs("", None, Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(
        out, "rust_skip=\npage_skip=\n",
        "no answer of GitHub's: what changed is not known"
    );
    // The nightly run asks GitHub for no change and leaves out nothing, whatever an answer of an earlier request holds.
    let (ok, said, out) = outputs("true", Some(&listed(&["docs/a.md"])), Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(out, "rust_skip=\npage_skip=\n", "the nightly run");
    let (ok, said, out) = outputs("", Some(&listed(&["docs/a.md"])), None);
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
    assert_eq!(out, "", "a file of groups that cannot be read leaves no output");
}

// The test job leaves out, from nextest's run, the tests of the groups that `scope` says the change does not touch, as
// one filterset given with `-E`, and gives nextest none where it says none.
#[test]
fn the_test_job_gives_nextest_the_filterset_scope_says_and_none_where_it_says_none() {
    let step = script_of("ci.yml", "cargo nextest run");
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    let cargo = dir.path().join("cargo.sh");
    // One line for each word a call is given, a line of `--` after it: where a word begins and ends is what matters.
    std::fs::write(
        &cargo,
        format!(
            "cargo() {{ printf '%s\\n' \"$@\" >> '{0}'; echo -- >> '{0}'; }}\n",
            calls.display()
        ),
    )
    .unwrap();
    let run = |skip: &str| {
        std::fs::write(&calls, "").unwrap();
        let env = [
            ("BASH_ENV", cargo.to_str().unwrap()),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("RUST_SKIP", skip),
            ("TEST_STOP", ""),
        ];
        let (ok, said) = try_script(&as_a_step(&step), dir.path(), &env);
        assert!(ok, "{said}");
        let calls = read(&calls);
        let words: Vec<&str> = calls.lines().take_while(|l| *l != "--").collect();
        words.iter().map(|w| w.to_string()).collect::<Vec<_>>()
    };
    let words = run("");
    assert!(
        words.starts_with(&["nextest".to_string(), "run".to_string()]),
        "{words:?}"
    );
    assert!(
        !words.iter().any(|w| w == "-E"),
        "no filterset where none is said: {words:?}"
    );
    let said = "not ((binary_id(=a::b) & test(=slow)) | (test(=x)))";
    let words = run(said);
    let at = words.iter().position(|w| w == "-E").expect("a filterset is given");
    assert_eq!(words[at + 1], said, "the filterset is one word: {words:?}");
    assert_eq!(words.iter().filter(|w| *w == "-E").count(), 1, "{words:?}");
    assert!(
        !words.iter().any(|w| w == "--partition"),
        "the one job runs every test: {words:?}"
    );
}

// The page's tests are given the files `scope` says, in the variable the page's configuration reads, and each of the two
// jobs that run tests is given what `scope` outputs, nothing else of it.
#[test]
fn the_jobs_that_run_tests_are_given_what_scope_outputs_for_the_groups() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let scope = under(&jobs, "scope").join("\n");
    for output in ["rust_skip", "page_skip"] {
        assert!(
            scope.contains(&format!("      {output}: ${{{{ steps.groups.outputs.{output} }}}}")),
            "scope does not output {output}"
        );
    }
    let tests = under(&jobs, "test").join("\n");
    assert!(
        tests.contains("RUST_SKIP: ${{ needs.scope.outputs.rust_skip }}"),
        "{tests}"
    );
    let page = under(&jobs, "page-tests").join("\n");
    assert!(
        page.contains("WF_AGENTS_PAGE_SKIP: ${{ needs.scope.outputs.page_skip }}"),
        "{page}"
    );
    // The nightly run is given the time the tests of its groups may take, which is more than a merge's run.
    for job in ["test", "page-tests"] {
        let own: Vec<&str> = (under(&jobs, job).into_iter())
            .filter(|l| l.starts_with("    timeout-minutes:"))
            .collect();
        assert_eq!(own.len(), 1, "{job}: {own:?}");
        assert!(own[0].contains("inputs.nightly && 120 ||"), "{job}: {}", own[0]);
    }
}

// Each filterset of the groups matches at least one test, which the job of the Rust tests says after they have
// run: one that matches none is told by its text, the others after it are still looked at, and a filterset that
// matches while another does not is not taken for the group's. A file of groups that cannot be read fails it.
#[test]
fn the_test_job_fails_a_filterset_of_a_group_that_matches_no_test_and_says_which() {
    let step = script_of("ci.yml", "nightly_groups.py selectors");
    let run = |groups: &str, matching: &str| {
        let dir = with_groups(groups);
        let calls = dir.path().join("calls");
        let cargo = dir.path().join("cargo.sh");
        // `cargo nextest list` prints a line for each test the filterset it is given matches: here, one of those whose
        // text holds `matching`, as nextest prints one for a test it lists.
        std::fs::write(
            &cargo,
            format!(
                "cargo() {{\n  echo \"$*\" >> '{0}'\n  case \"$*\" in *'{1}'*) echo 'binary::test a_test' ;; esac\n}}\n",
                calls.display(),
                matching
            ),
        )
        .unwrap();
        let env = [("BASH_ENV", cargo.to_str().unwrap())];
        let (ok, said) = try_script(&as_a_step(&step), dir.path(), &env);
        (ok, said, if calls.exists() { read(&calls) } else { String::new() })
    };
    // `test(=slow)` also begins `test(=slower)`, so the stand-in names a word that tells them apart.
    let (ok, said, calls) = run(GROUPS, "(=slow");
    assert!(ok, "every filterset matches a test: {said}");
    assert_eq!(calls.lines().count(), 2, "each filterset is looked at: {calls}");
    let (ok, said, calls) = run(GROUPS, "slower)");
    assert!(!ok, "`test(=slow)` matches no test: {said}");
    assert!(
        said.contains("No test matches the filterset of a nightly group: test(=slow)"),
        "{said}"
    );
    assert!(
        !said.contains("test(=slower)\n"),
        "the one that matches is not said: {said}"
    );
    assert_eq!(
        calls.lines().count(),
        2,
        "the filterset after the one that failed is looked at too: {calls}"
    );
    for call in calls.lines() {
        assert!(call.starts_with("nextest list "), "{call}");
        assert!(
            call.contains("--message-format oneline") && call.contains(" -E "),
            "{call}"
        );
    }
    let (ok, said, calls) = run("[group", "x");
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
    assert_eq!(calls, "", "no filterset is looked at where the file cannot be read");
}

// `check` knows the jobs of the full workflow when it is called, which GitHub may list by the name of the job that calls
// it before their own (`ci / test`), as it knows them listed by their own. Where its filter looks only at the
// whole name, a called run that is red says no job did not pass.
#[test]
fn check_names_the_jobs_that_did_not_pass_whether_or_not_the_callers_name_stands_before_theirs() {
    let found = script_of("ci.yml", "red=false");
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(
        &gh,
        r#"gh() {
  local filter=""
  while [ $# -gt 0 ]; do
    if [ "$1" = --jq ]; then filter=$2; fi
    shift
  done
  if [ -n "$filter" ]; then jq -r "$filter" "$RUNNER_TEMP/jobs.json"; else echo "log line"; fi
}
"#,
    )
    .unwrap();
    let list = |prefix: &str| {
        format!(
            r#"{{"jobs":[
        {{"id":1,"name":"{prefix}scope","conclusion":"success"}},
        {{"id":2,"name":"{prefix}tree","conclusion":"success"}},
        {{"id":3,"name":"{prefix}page","conclusion":"success"}},
        {{"id":4,"name":"{prefix}page tests","conclusion":"cancelled"}},
        {{"id":5,"name":"{prefix}lint","conclusion":"success"}},
        {{"id":6,"name":"{prefix}test","conclusion":"failure"}},
        {{"id":7,"name":"{prefix}check","conclusion":null,"status":"in_progress"}}]}}"#
        )
    };
    for (prefix, shown) in [("", "page tests, test"), ("ci / ", "ci / page tests, ci / test")] {
        std::fs::write(dir.path().join("jobs.json"), list(prefix)).unwrap();
        let env = [
            ("SCOPE", "success"),
            ("TREE", "success"),
            ("PAGE", "success"),
            ("PAGE_TESTS", "success"),
            ("LINT", "success"),
            ("TEST", "failure"),
            ("TREE_ONLY", "false"),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        let (ok, said) = try_script(&found, dir.path(), &env);
        assert!(!ok, "a run with a failed job ends red: {said}");
        let line = said
            .lines()
            .find(|l| l.starts_with("Did not pass:"))
            .unwrap_or_default();
        assert_eq!(line, format!("Did not pass: {shown}."), "jobs named {prefix:?}…");
    }
}

// The script that reads the groups has its own cases, run here: where a group is kept or left out for a change, the
// nightly run, a change GitHub cannot say, the selectors, and each way the file can be wrong. About a tenth of a second.
#[test]
fn the_groups_script_keeps_its_cases() {
    let done = Command::new("python3")
        .arg("-I")
        .arg(root().join(".config/nightly_groups_test.py"))
        .output()
        .expect("python3 starts");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(done.status.success(), "{said}");
    assert!(said.contains("OK"), "{said}");
}

// The repository's own file of groups is of the form the script reads, and every path and page file in it is in the
// repository, as the workflow's steps rely on.
#[test]
fn the_repositorys_groups_are_of_the_form_the_script_reads_and_name_what_exists() {
    let done = Command::new("python3")
        .arg("-I")
        .arg(root().join(".config/nightly_groups.py"))
        .arg("check")
        .output()
        .expect("python3 starts");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(said.is_empty() && done.stdout.is_empty(), "{said}");
}

// ---- The checkout and the build each work keeps (`.github/work-build.sh`) ----

/// The script run as the jobs run it, on a machine and with a repository of the test's own. Linux alone: the script runs
/// on the owner's machine, and takes its locks with util-linux's `flock`. A test waits on the locks themselves, which
/// `/proc/locks` lists with those that wait for them, and never for a time.
#[cfg(target_os = "linux")]
mod work_build {
    use std::fs::{File, create_dir_all, write};
    use std::os::unix::fs::MetadataExt;
    use std::path::PathBuf;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime};

    use super::{read, root};

    /// What a test waits for it waits for up to this long, which costs nothing once it holds.
    const A_MINUTE: Duration = Duration::from_secs(60);

    struct Machine {
        dir: tempfile::TempDir,
    }

    impl Machine {
        /// A machine whose runners have kept nothing, and the repository, `owner/repository` on the host.
        fn new() -> Machine {
            let machine = Machine {
                dir: tempfile::tempdir().unwrap(),
            };
            create_dir_all(machine.repository()).unwrap();
            create_dir_all(machine.builds()).unwrap();
            machine.git(machine.repository(), &["init", "-q"]);
            machine
        }

        fn repository(&self) -> PathBuf {
            self.dir.path().join("host/owner/repository")
        }

        fn builds(&self) -> PathBuf {
            self.dir.path().join("home/work-builds/wf-agents")
        }

        /// What a job has of its own: the runner's temporary directory, with the file the job's variables are put in.
        fn job(&self, job: &str) -> PathBuf {
            self.dir.path().join("jobs").join(job)
        }

        fn git(&self, dir: PathBuf, args: &[&str]) -> String {
            let done = Command::new("git")
                .args(["-c", "user.name=Someone", "-c", "user.email=someone@example.com"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(dir)
                .output()
                .expect("git starts");
            let said = String::from_utf8_lossy(&done.stderr);
            assert!(done.status.success(), "git {args:?}: {said}");
            String::from_utf8_lossy(&done.stdout).trim().to_string()
        }

        /// A commit of the repository that writes these files.
        fn commit(&self, files: &[(&str, &str)]) -> String {
            for (file, text) in files {
                write(self.repository().join(file), text).unwrap();
            }
            self.git(self.repository(), &["add", "."]);
            self.git(self.repository(), &["commit", "-q", "-m", "A change"]);
            self.git(self.repository(), &["rev-parse", "HEAD"])
        }

        /// The script with these arguments, in a job.
        fn script(&self, job: &str, args: &[&str]) -> Command {
            create_dir_all(self.job(job)).unwrap();
            let mut script = Command::new("bash");
            script
                .arg(root().join(".github/work-build.sh"))
                .args(args)
                .env("HOME", self.dir.path().join("home"))
                .env("RUNNER_TEMP", self.job(job))
                .env("GITHUB_ENV", self.job(job).join("env"))
                .env("GITHUB_SERVER_URL", self.dir.path().join("host"))
                .env("GITHUB_REPOSITORY", "owner/repository")
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            script
        }

        /// What the script said, and whether it ended well.
        fn said(&self, job: &str, args: &[&str]) -> (bool, String) {
            let done = self.script(job, args).output().expect("bash starts");
            let mut said = String::from_utf8_lossy(&done.stdout).into_owned();
            said.push_str(&String::from_utf8_lossy(&done.stderr));
            (done.status.success(), said)
        }

        fn run(&self, job: &str, args: &[&str]) -> String {
            let (ok, said) = self.said(job, args);
            assert!(ok, "{args:?}: {said}");
            said
        }

        /// The checkout the job's later steps find.
        fn checkout(&self, job: &str) -> PathBuf {
            let env = read(&self.job(job).join("env"));
            PathBuf::from(env.trim().strip_prefix("CHECKOUT=").expect("the job's checkout"))
        }

        fn lock(&self, name: &str) -> PathBuf {
            self.builds().join(format!("{name}.lock"))
        }

        /// Whether nothing holds a lock.
        fn free(&self, name: &str) -> bool {
            let mut tried = Command::new("flock");
            let tried = tried.arg("-n").arg(self.lock(name)).arg("true").status();
            tried.expect("flock starts").success()
        }

        /// Whether a process waits for a lock.
        fn waited_for(&self, name: &str) -> bool {
            let inode = self.lock(name).metadata().expect("the lock's file").ino();
            let locks = read(&PathBuf::from("/proc/locks"));
            (locks.lines()).any(|l| l.contains("-> FLOCK") && l.contains(&format!(":{inode} ")))
        }

        /// Marks a directory as taken for a role at a time.
        fn used(&self, name: &str, at: SystemTime) {
            create_dir_all(self.builds().join(name)).unwrap();
            let mark = File::create(self.builds().join(name).join("test.used")).unwrap();
            mark.set_modified(at).unwrap();
        }
    }

    fn until(what: &str, mut held: impl FnMut() -> bool) {
        let end = Instant::now() + A_MINUTE;
        while !held() {
            assert!(Instant::now() < end, "{what}");
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The processes that hold the locks end with the test, as a runner ends a job's with the job.
    impl Drop for Machine {
        fn drop(&mut self) {
            let Ok(jobs) = std::fs::read_dir(self.dir.path().join("jobs")) else {
                return;
            };
            for job in jobs.flatten() {
                for role in ["test", "lint"] {
                    let _ = self.said(&job.file_name().to_string_lossy(), &["release", role]);
                }
            }
        }
    }

    // A new work's directory is at the commit, with what main's holds built in it, and its origin is the host; the one of
    // the other role is another, which a job may take meanwhile. A tenth of a second.
    #[test]
    fn a_new_work_starts_from_what_mains_holds_built() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        machine.run("upkeep", &["take", "main", "test", &commit]);
        let main = machine.checkout("upkeep");
        for (file, text) in [
            ("client/node_modules/package/index.js", "a package"),
            ("target/ci/deps/libdependency.rlib", "a dependency"),
            ("target/ci/.fingerprint/dependency/invoked.timestamp", "a record"),
            ("target/ci/build/dependency/output", "a record"),
            ("target/ci/.cargo-lock", ""),
        ] {
            create_dir_all(main.join(file).parent().unwrap()).unwrap();
            write(main.join(file), text).unwrap();
        }
        machine.run("upkeep", &["release", "test"]);

        machine.run("tests", &["take", "205", "test", &commit]);
        let work = machine.checkout("tests");
        assert_eq!(work, machine.builds().join("205/test"));
        assert_eq!(read(&work.join("client/node_modules/package/index.js")), "a package");
        assert_eq!(read(&work.join("target/ci/deps/libdependency.rlib")), "a dependency");
        // What cargo writes into is the work's own, or a build of one work would be taken for another's; and so is the
        // lock a build takes, or a work would wait for another.
        for own in [
            "target/ci/.fingerprint/dependency/invoked.timestamp",
            "target/ci/build/dependency/output",
        ] {
            assert_eq!(read(&work.join(own)), "a record");
            write(work.join(own), "the work's").unwrap();
            assert_eq!(read(&main.join(own)), "a record", "{own} is main's file");
        }
        assert!(!work.join("target/ci/.cargo-lock").exists());
        assert_eq!(read(&work.join("source")), "one");
        assert_eq!(machine.git(work.clone(), &["rev-parse", "HEAD"]), commit);
        assert_eq!(
            machine.git(work, &["remote", "get-url", "origin"]),
            machine.repository().display().to_string()
        );
        machine.run("lints", &["take", "205", "lint", &commit]);
        assert_eq!(machine.checkout("lints"), machine.builds().join("205/lint"));
    }

    // A later commit changes only the files that differ: one that does not keeps its time, by which cargo takes it for
    // unchanged, though its time is not what git recorded, and what the last job left goes, but for what it built. A
    // tenth of a second.
    #[test]
    fn a_checkout_moved_to_a_commit_writes_only_what_differs_and_keeps_what_was_built() {
        let machine = Machine::new();
        let first = machine.commit(&[("kept", "one"), ("changed", "one"), (".gitignore", "target/\n")]);
        machine.run("first", &["take", "205", "test", &first]);
        let work = machine.checkout("first");
        let before = SystemTime::now() - Duration::from_secs(1000);
        let kept = File::options().write(true).open(work.join("kept")).unwrap();
        kept.set_modified(before).unwrap();
        create_dir_all(work.join("target")).unwrap();
        write(work.join("target/built"), "a test").unwrap();
        write(work.join("left"), "by the last job").unwrap();
        machine.run("first", &["release", "test"]);

        let second = machine.commit(&[("changed", "two")]);
        machine.run("second", &["take", "205", "test", &second]);
        assert_eq!(read(&work.join("changed")), "two");
        let time = work.join("kept").metadata().unwrap().modified().unwrap();
        assert_eq!(time, before, "a file that does not differ is not written");
        assert_eq!(read(&work.join("target/built")), "a test");
        assert!(!work.join("left").exists());
    }

    // Two jobs that take one directory take turns: the second waits until the first gives it back, and has it then. A
    // tenth of a second.
    #[test]
    fn two_jobs_that_take_one_directory_take_turns() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        machine.run("first", &["take", "205", "test", &commit]);
        assert!(!machine.free("205.test"), "the first job holds it");
        let mut second = (machine.script("second", &["take", "205", "test", &commit]).spawn()).expect("bash starts");
        until("the second job waits for the lock", || machine.waited_for("205.test"));
        assert!(!machine.job("second").join("env").exists(), "it went on");
        machine.run("first", &["release", "test"]);
        assert!(second.wait().expect("the second job's step ends").success());
        assert_eq!(machine.checkout("second"), machine.builds().join("205/test"));
        assert!(!machine.free("205.test"), "the second job holds it");
        machine.run("second", &["release", "test"]);
        until("the lock is given back", || machine.free("205.test"));
    }

    // A directory's name is one name, and a commit its 40 digits: what else is given takes nothing, and the step that
    // gives the directory back, which runs in any case, has nothing to give back. Some hundredths of a second.
    #[test]
    fn a_name_that_leads_elsewhere_or_a_commit_not_written_whole_takes_nothing() {
        let machine = Machine::new();
        let commit = "0123456789abcdef0123456789abcdef01234567";
        for args in [
            ["take", "../205", "test", commit],
            ["take", "", "test", commit],
            ["take", "205", "../test", commit],
            ["take", "205", "test", "main"],
            ["take", "205", "test", "--upload-pack=x"],
        ] {
            let (ok, said) = machine.said("job", &args);
            assert!(!ok && said.contains("::error::"), "{args:?}: {said}");
        }
        assert_eq!(std::fs::read_dir(machine.builds()).unwrap().count(), 0);
        machine.run("job", &["release", "test"]);
    }

    // What is removed: the directory of a work whose merge is on main, by the line that names it, and one no job has taken
    // for a day; never main's, nor one a job holds. A tenth of a second.
    #[test]
    fn the_directories_of_merged_works_and_those_no_job_takes_are_removed() {
        let machine = Machine::new();
        let main = machine.builds().join("main/test");
        create_dir_all(&main).unwrap();
        machine.git(main.clone(), &["init", "-q"]);
        let merge = "Do a thing\n\nItem: 7\nWork: W104";
        machine.git(main, &["commit", "-q", "--allow-empty", "-m", merge]);
        let now = SystemTime::now();
        let long_ago = now - Duration::from_secs(25 * 60 * 60);
        for (name, at) in [
            ("main", long_ago),
            ("7", now),
            ("10", now),
            ("101", long_ago),
            ("102", long_ago),
            ("104", now),
            ("14900k-2", now),
            ("pr-9", long_ago),
        ] {
            machine.used(name, at);
        }
        let mut holder = Command::new("flock")
            .arg(machine.lock("102.lint"))
            .arg("cat")
            .stdin(Stdio::piped())
            .spawn()
            .expect("flock starts");
        until("the lock is held", || !machine.free("102.lint"));
        let said = machine.run("upkeep", &["clean"]);
        drop(holder.stdin.take());
        holder.wait().expect("flock ends");
        let mut left: Vec<String> = (std::fs::read_dir(machine.builds()).unwrap())
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_dir())
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        left.sort();
        assert_eq!(left, ["10", "102", "14900k-2", "7", "main"], "{said}");
        assert!(
            said.contains("/104, ") && said.contains(": its work has merged"),
            "{said}"
        );
        assert!(said.contains("/102, ") && said.contains("which a job holds"), "{said}");
    }
}
