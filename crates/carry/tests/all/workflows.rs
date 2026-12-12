//! The repository's CI workflows as the engine relies on them. The engine runs the workflows the project declares
//! (`ci` in wf-agents.toml) by hand on the commit it gives, finds its own run by the value it gives (`call`) in the
//! run's name, and judges a run by the conclusions of its jobs and by the JUnit of its tests in the artifact
//! `test-results`, or by the CSV file of a measurement; so a job renamed, or added to the wrong workflow, or a trigger
//! changed, or JUnit left out, changes what a green run means. GitHub is the reference for the workflow syntax; the comments at the head of each
//! workflow say what it must and must not hold.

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
            "several, in both directories of the tree",
            Some(files(&["design/principles/a.md", "design/decisions/b.md"])),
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

// The full workflow runs when the engine asks for it by hand, and once for a pull request into `main` that is neither a
// work's nor a fork's: when it is opened as ready for review, or made ready for review. A draft runs nothing, and nor
// does a push to a pull request or to `main`: the engine reads only the runs it asked for, which the pull request of a
// work's branch would only repeat; a fork's code must not run on the owner's machine; nothing reads a push to `main`;
// and a pull request checked at each push runs rounds that the next push makes useless.
#[test]
fn the_full_workflow_runs_by_hand_and_on_the_pull_requests_of_neither_a_work_nor_a_fork() {
    let text = workflow("ci.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["workflow_call", "workflow_dispatch", "pull_request"]);
    let branches: Vec<&str> = (under(&on, "pull_request").iter())
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(branches, ["main"], "the branches of pull_request");
    // Only these two events of a pull request: a push (`synchronize`) or a reopening starts no run. Written on one line,
    // so that the lines above, which read the list of branches, see none of them.
    assert!(
        under(&on, "pull_request")
            .iter()
            .any(|l| l.trim() == "types: [opened, ready_for_review]"),
        "the types of pull_request"
    );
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
    // The jobs of the code also stay out of a run where only the design tree changed, as `scope` says. They need
    // `scope`, which is skipped for a draft, so they carry no term for it.
    let guard = format!(
        "if: ${{{{ needs.scope.outputs.tree_only != 'true' && (github.event_name != 'pull_request' || (github.event.pull_request.head.repo.full_name == github.repository && {work})) }}}}"
    );
    // `scope` and `tree` build nothing and run on GitHub's machines, so a fork's pull request gets them; a work's of this
    // repository does not, as with `check`. A draft pull request is opened without a run: it runs when it is made ready
    // for review.
    let ready = "(github.event_name != 'pull_request' || !github.event.pull_request.draft)";
    let light = format!(
        "if: ${{{{ {ready} && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work}) }}}}"
    );
    // `check` is skipped with the rest on a work's pull request of this repository, so that the run is not red there; on a
    // fork's, whatever its branch is called, it stays, red, since its jobs are skipped.
    let check = format!(
        "if: ${{{{ always() && {ready} && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work}) }}}}"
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

// A job on a machine only the engine dispatches to has no other source than the engine: every self-hosted job of the three
// workflows the engine dispatches (fast, ci, measure) takes the machine from the input the engine fills, and no workflow,
// a comment included, names the label `nuc` itself, so that no push, schedule, pull request or hand-made run can put a job
// there by the file alone. Fails where a dispatched workflow keeps a machine of its own for a job, or where a workflow
// names `nuc`.
#[test]
fn only_the_engine_puts_a_job_on_the_machine_it_dispatches_to_alone() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("the workflows are listed")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml"))
        .collect();
    files.sort();
    assert!(files.len() >= 7, "the workflows are found: {files:?}");
    for file in &files {
        let text = workflow(file);
        for line in text.lines() {
            let named = (line.split(|c: char| !c.is_alphanumeric())).any(|word| word.eq_ignore_ascii_case("nuc"));
            assert!(
                !named,
                "{file} names the label of a machine only the engine dispatches to: {line:?}"
            );
        }
        if ["fast.yml", "ci.yml", "measure.yml"].contains(&file.as_str()) {
            let hosted: Vec<&str> = (text.lines())
                .filter(|line| line.trim_start().starts_with("runs-on:") && line.contains("self-hosted"))
                .collect();
            assert!(!hosted.is_empty(), "{file} has a job on a machine of the project's own");
            for line in hosted {
                assert!(
                    line.contains("inputs.runner"),
                    "{file}: a self-hosted job picks no machine: {line:?}"
                );
            }
        }
    }
}

// A workflow the engine runs by hand takes the commit to test, the value that finds its run and the machine the engine
// picked, and its name holds the value and the machine, so that the engine tells its run from every other of the workflow
// and, after it started again, knows which machine the run is on; each job tests that commit.
#[test]
fn each_workflow_the_engine_runs_takes_a_commit_a_call_and_a_machine_and_names_its_run_by_them() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        for input in ["commit", "call", "runner"] {
            assert!(
                inputs.iter().any(|i| i == input),
                "{file}: no input {input} in {inputs:?}"
            );
        }
        let run_name = text.lines().find(|l| l.starts_with("run-name:")).unwrap_or_default();
        assert!(run_name.contains("inputs.call"), "{file}: {run_name:?}");
        assert!(
            run_name.contains(" on ") && run_name.contains("inputs.runner"),
            "{file}: {run_name:?}"
        );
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

/// The line of a job's steps that gives the shell every step runs in where it names none: the box of the directory the
/// job takes (`.github/work-build.sh box`).
const THE_BOX: &str = "shell: bash ${{ github.workspace }}/workflow/.github/work-build.sh box {0}";

/// Holds that a job runs every step in the box but the one that takes its directory and the one that gives it back, which
/// run in bash outside it: the job's shell is the box, and those two steps alone name another. `job` is the job's lines,
/// trimmed; `take` and `back` are where the two steps' `run:` lines stand.
fn boxed(what: &str, job: &[&str], take: usize, back: usize) {
    let shells: Vec<usize> = (0..job.len()).filter(|n| job[*n].starts_with("shell:")).collect();
    let defaults = (job.iter()).position(|l| *l == "defaults:");
    let shell_of_job = defaults.map(|d| (d + 1, d + 2));
    assert_eq!(
        shell_of_job.map(|(run, shell)| (job[run], job[shell])),
        Some(("run:", THE_BOX)),
        "{what}: the job's shell is not the box"
    );
    let own = |run: usize| (shells.iter().rev()).find(|n| **n < run).map(|n| job[*n]);
    assert_eq!(
        own(take),
        Some("shell: bash"),
        "{what}: the step that takes the directory runs in the box"
    );
    assert_eq!(
        own(back),
        Some("shell: bash"),
        "{what}: the step that gives it back runs in the box"
    );
    assert_eq!(
        shells.len(),
        3,
        "{what}: another step names a shell of its own: {job:?}"
    );
}

// The jobs that compile the Rust work in the directory the owner's machine keeps for the work (`work`), each in the
// role's own: both workflows take it, at the commit given, so that what one built serves the other, and give it back
// whatever became of the steps between. The script comes with the workflow's own commit, main's where the engine runs
// it, and not with the commit tested, which may be older than the script. Every other step of the job runs in the box
// in which the directory stands at the one path every directory is built at, as does each step of the job that builds
// main's.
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
            assert_eq!(job[back - 2], "if: ${{ always() }}", "{file}: {role}");
            assert!(
                !job.iter().any(|l| l.starts_with("ref:")),
                "{file}: {role}: the script is checked out at another commit than the workflow's"
            );
            let take = at(&format!(
                "run: bash workflow/.github/work-build.sh take \"$NAME\" {role} \"$COMMIT\""
            ));
            boxed(&format!("{file}: {role}"), &job, take, back);
        }
    }
    let text = workflow("work-builds.yml");
    let lines = under(&block(&text, "jobs"), "main");
    let job: Vec<&str> = lines.iter().map(|l| l.trim().trim_start_matches("- ")).collect();
    let at = |line: &str| {
        (job.iter())
            .position(|l| *l == line)
            .unwrap_or_else(|| panic!("no {line:?}"))
    };
    let take = at("run: bash workflow/.github/work-build.sh take main \"$ROLE\" \"$GITHUB_SHA\"");
    let back = at("run: bash workflow/.github/work-build.sh release \"$ROLE\"");
    boxed("work-builds.yml: main", &job, take, back);
}

// What a new work starts from is built by the commands of the jobs that use it, or cargo takes none of it for theirs:
// of the tests, what is built before they run, with the cargo profile the fast workflow's command is given too. The
// workflow that builds it, and removes what is of no more use, runs on a push to main and once a day, and for no pull
// request, whose code it would run on the owner's machine.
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
    let build = script_of("work-builds.yml", "cargo nextest run");
    assert!(
        !build.contains("cargo clean"),
        "main's build is kept whole, as a new work starts from it: {build}"
    );
    let built = |marker: &str| {
        let mut lines = build.lines().map(str::trim).filter(|l| l.starts_with(marker));
        lines.next().unwrap_or_else(|| panic!("no {marker}: {build}"))
    };
    let tests = built("cargo nextest run");
    let tests = tests.strip_suffix(" --no-run").expect("it runs no test");
    assert!(
        workflow("ci.yml").contains(&format!("{tests} ")),
        "ci.yml does not build the tests by {tests:?}"
    );
    assert!(
        tests.contains(" --cargo-profile ci ")
            && script_of("fast.yml", "ci/fast_rust_tests.py").contains(" --cargo-profile ci "),
        "the fast workflow's command builds with another profile than {tests:?}"
    );
    let lint = built("cargo clippy");
    assert!(
        workflow("ci.yml").contains(&format!("run: {lint}\n")),
        "ci.yml does not lint by {lint:?}"
    );
    // The fast lint's clippy, which `ci/fast_lint.py` runs on the crates a change touched, with the same targets and
    // the same lints as main's build, so that what main built serves it.
    assert!(
        script_of("fast.yml", "LINT_BASE").contains("python3 -I ci/fast_lint.py"),
        "fast.yml does not lint by ci/fast_lint.py"
    );
    let command = read(&root().join("ci/fast_lint.py"));
    assert!(
        lint.contains(" --all-targets ") && lint.ends_with(" -- -D warnings"),
        "main's lint: {lint}"
    );
    assert!(
        command.contains(r#""--all-targets"]"#) && command.contains(r#"CLIPPY_LINTS = ["--", "-D", "warnings"]"#),
        "ci/fast_lint.py's clippy builds otherwise than main's lint"
    );
}

// A test's stop comes from the engine: the line it gives as the input `test_stop`, in whole seconds, is put in a copy of
// nextest's file, which the step of ci.yml runs nextest with; with none, nextest runs with the repository's file as it
// is, and a value that is no whole number of seconds fails the step before any test runs. The step is run under bash
// with a `cargo` that says what it was given, and the copy it names is read as TOML, which also holds the repository's
// file to carry no `[profile.ci]` table of its own, as the copy would then name it twice. How fast.yml gives the stop
// to the command that runs its tests is the next test's. A few milliseconds under bash.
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
    let script = ci[0].clone();
    let dir = tempfile::tempdir().unwrap();
    // The runner's temporary directory, which the runner makes before the job begins.
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(&temp).unwrap();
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

// What a run uploads for the engine is JUnit, all of it in the one artifact `test-results`: the full workflow's jobs
// each upload theirs in a file named by the job, nextest's of the Rust tests and vitest's of the page's tests, and the
// job `check` makes them one; the fast workflow uploads its own, in a directory named by its job `test`, so that the
// engine reads each file in it as the job's. The job `tree` always uploads a file, so that a run of only the design
// tree has results the engine reads.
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
    assert!(
        fast.lines()
            .any(|l| l.trim() == "path: ${{ runner.temp }}/test-results"),
        "fast.yml uploads the directory of the results, which holds the directory of the job `test`"
    );
    for command in ["ci/fast_rust_tests.py", "ci/fast_page_tests.py"] {
        let script = script_of("fast.yml", command);
        assert!(
            script.contains("--results \"$RUNNER_TEMP/test-results/test\""),
            "{command} does not write the results in the directory of the job `test`, which the engine reads as the \
             job's: {script}"
        );
    }
}

// The seconds each step of the fast check took, which the engine reads to judge each step by its own history: the lint
// job writes its file in a directory named by the job, `lint`, under the directory it uploads as an artifact of its own
// (`test-results-lint`, since an artifact is written by one job), so that the engine reads it as the job's; and each
// command of the tests job writes its file into the directory of the job `test`, which the job uploads as
// `test-results`. A path that is not the same in the two places uploads nothing, which the upload does not fail for.
#[test]
fn the_lint_job_uploads_the_seconds_of_its_steps_in_an_artifact_of_its_own_under_the_name_of_its_job() {
    let lint = fast_script("ci/fast_lint.py --results");
    assert!(
        lint.contains("--results \"$RUNNER_TEMP/lint-results/lint\""),
        "the lint job does not write its seconds in the directory `lint` of what it uploads: {lint}"
    );
    let text = workflow("fast.yml");
    let jobs = block(&text, "jobs");
    let lines = under(&jobs, "lint");
    let upload = lines
        .iter()
        .position(|l| l.trim() == "name: test-results-lint")
        .expect("the lint job uploads no test-results-lint");
    let upload_path = lines[upload..]
        .iter()
        .find(|l| l.trim().starts_with("path:"))
        .expect("the upload names no path")
        .trim();
    assert_eq!(upload_path, "path: ${{ runner.temp }}/lint-results");
    // It uploads whatever came of the lint, a failed one included, as the tests job does.
    assert!(
        lines[..upload].iter().rev().take(3).any(|l| l.contains("!cancelled()")),
        "the upload of the lint's seconds is not made where the lint failed"
    );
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

// A test is named to the fast workflow by the name its results give it, and the workflow runs it by that name as it
// is: the Rust tests by the command that finds each name's test program in the sources and builds only those programs
// (`ci/fast_rust_tests.py`, which has tests of its own), never by a build of every test program; a page test by the
// command that finds its file in the sources (`ci/fast_page_tests.py`), never by vitest's list of every test, which
// loads every test file. The browser is installed with the page's packages, never at a request. It speaks of no
// separator a project's tests might use, and of no setting or tool the engine no longer has.
#[test]
fn the_fast_workflow_selects_tests_by_their_names_as_they_are() {
    let text = workflow("fast.yml");
    let test = under(&block(&text, "jobs"), "test").join("\n");
    for command in ["python3 -I ci/fast_rust_tests.py", "python3 -I ci/fast_page_tests.py"] {
        assert!(test.contains(command), "the tests are not run by {command}: {test}");
    }
    assert!(
        !test.contains("cargo nextest run") && !test.contains("cargo build") && !test.contains("vitest list"),
        "the job builds or lists every test: {test}"
    );
    let install = script_of("fast.yml", "playwright install");
    let (packages, browser) = (install.find("npm ci"), install.find("playwright install"));
    assert!(
        packages.is_some() && packages < browser && install.contains("if [ \"$(cat node_modules/.wf-lock"),
        "the browser is installed at another time than the packages: {install}"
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

// `node_modules` says by two marks what was installed in it, each with the lock it was installed for: `.wf-lock` the
// packages, written by every workflow that runs `npm ci`, and `.wf-browser` the browser of the page's tests, which
// main's build and the fast workflow's tests install where its mark is not their lock. A directory main takes from a
// work's full check holds the packages without the browser, as that check installs the browser elsewhere; were one mark
// both, main would take the packages' for the browser's and no job would install the browser. So each mark is written
// only right after what it marks, and the browser's install is guarded by its own mark. The full workflow has no
// browser's mark.
#[test]
fn the_packages_and_the_browser_are_each_marked_only_where_they_are_installed() {
    let mut browsers = 0;
    for file in ["ci.yml", "fast.yml", "work-builds.yml"] {
        for (at, script) in scripts(&workflow(file)) {
            let lines: Vec<&str> = script.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
            for (n, line) in lines.iter().enumerate() {
                let before = |k: usize| n.checked_sub(k).map(|i| lines[i]).unwrap_or("");
                if line.ends_with("> node_modules/.wf-lock") {
                    assert_eq!(before(1), "npm ci", "{file}:{at}: the packages' mark without npm ci");
                }
                if line.contains(".wf-browser") {
                    assert_ne!(
                        file, "ci.yml",
                        "{file}:{at}: the full check reads or writes the browser's mark"
                    );
                }
                // The full check's page tests install the browser in a checkout of the runner's, which has no mark.
                if line.contains("playwright install") && file != "ci.yml" {
                    browsers += 1;
                    let guard = "if [ \"$(cat node_modules/.wf-browser 2>/dev/null)\" != \"$lock\" ]; then";
                    assert_eq!(before(1), guard, "{file}:{at}: the browser has another guard");
                    let after = lines.get(n + 1).copied().unwrap_or("");
                    assert_eq!(
                        after, "echo \"$lock\" > node_modules/.wf-browser",
                        "{file}:{at}: the browser is installed without its mark"
                    );
                }
                if line.ends_with("> node_modules/.wf-browser") {
                    assert!(
                        before(1).contains("playwright install"),
                        "{file}:{at}: the browser's mark without its install"
                    );
                }
            }
        }
    }
    assert_eq!(
        browsers, 2,
        "main's build and the fast workflow's tests each install the browser once"
    );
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

// Every name given goes to the command that runs the Rust tests, which says which are no Rust test's for the page's
// steps: the step that reads the names writes each one a line, trimmed, whatever its form, so that a name of a page test
// with spaces in it stays whole. A run that names nothing reports no test, and says so. Under bash: a few milliseconds.
#[test]
fn the_names_given_are_written_one_a_line_for_the_command_that_runs_the_rust_tests() {
    let script = fast_script("Named: ");
    let dir = tempfile::tempdir().expect("a directory");
    let out = dir.path().join("output");
    let temp = dir.path().join("temp");
    let run = |tests: &str| {
        std::fs::write(&out, "").expect("the output file");
        if temp.exists() {
            std::fs::remove_dir_all(&temp).expect("an earlier job's directory removed");
        }
        let env = [
            ("TESTS", tests),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
        ];
        run_script(&script, dir.path(), &env)
    };
    let given = temp.join("names/given");

    let said = run("works\n  mod::a_row \nsome describe > its title\n\n");
    assert_eq!(read(&given), "works\nmod::a_row\nsome describe > its title\n");
    assert_eq!(read(&out), "named=true\n");
    assert!(said.contains("Named: some describe > its title\n"), "{said}");
    assert!(!temp.join("test-results/test/none.xml").exists());
    assert_eq!(std::fs::read_dir(temp.join("test-results/test")).unwrap().count(), 0);

    // With no line break, the names are split at white space.
    run("works mod::a_row");
    assert_eq!(read(&given), "works\nmod::a_row\n");

    // A run that names nothing reports no test, and says so.
    run(" \n");
    assert_eq!(read(&out), "named=false\n");
    assert_eq!(read(&temp.join("test-results/test/none.xml")), "<testsuites/>\n");
}

// The step of the Rust tests gives the command the names, the directory of the results, the file of the other names,
// the cargo profile and nextest's profile ci, and the stop the engine gave; a stop that is no whole number of seconds
// fails the step before the command runs. The step ends as the command ends, and says whether the command left names
// for the page's steps; a file of other names an earlier command left is never taken for this one's. The command is
// stood in for by a `python3` that keeps what it was given. Under bash: a few milliseconds.
#[test]
fn the_rust_step_gives_the_command_the_names_and_the_stop_and_says_whether_names_are_left_for_the_page() {
    let script = fast_script("ci/fast_rust_tests.py");
    let dir = tempfile::tempdir().expect("a directory");
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(temp.join("names")).expect("a directory");
    let out = dir.path().join("output");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        r#"python3() {
  echo "$*" >> "$STUB_DIR/calls"
  local others=""
  while [ $# -gt 0 ]; do
    if [ "$1" = --others ]; then others=$2; fi
    shift
  done
  if [ -n "$STUB_OTHERS" ]; then printf '%s' "$STUB_OTHERS" > "$others"; fi
  return "$STUB_CODE"
}
"#,
    )
    .expect("the stub");
    let run = |stop: &str, others: &str, code: &str| {
        std::fs::write(&out, "").expect("the output file");
        std::fs::write(&calls, "").expect("the calls");
        std::fs::write(temp.join("names/others"), "left by an earlier command\n").expect("a file");
        let env = [
            ("BASH_ENV", stub.to_str().expect("a path")),
            ("STUB_DIR", dir.path().to_str().expect("a path")),
            ("STUB_OTHERS", others),
            ("STUB_CODE", code),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
            ("TEST_STOP", stop),
        ];
        let (ok, said) = try_script(&script, dir.path(), &env);
        (ok, said, read(&calls), read(&out))
    };
    let t = temp.display();
    let asked = format!(
        "-I ci/fast_rust_tests.py --tests {t}/names/given --results {t}/test-results/test --others {t}/names/others \
         --cargo-profile ci --profile ci --prepare python3 -I ci/fast_lint.py --page-for"
    );

    let (ok, said, called, output) = run("", "", "0");
    assert!(ok, "{said}");
    assert_eq!(called, format!("{asked}\n"));
    assert_eq!(output, "others=false\n");

    let (ok, said, called, output) = run("12", "a describe > its title\n", "1");
    assert!(!ok, "a test that failed fails the step: {said}");
    assert_eq!(called, format!("{asked} --test-stop 12\n"));
    assert_eq!(output, "others=true\n");

    // The command could not run, and wrote no names: the page's steps are given none, not an earlier command's.
    let (ok, _, _, output) = run("", "", "2");
    assert!(!ok);
    assert_eq!(output, "others=false\n");

    for wrong in ["twelve", "0", "1.5", "-3", "12 s"] {
        let (ok, said, called, _) = run(wrong, "", "0");
        assert!(
            !ok && said.contains("test_stop is not a whole number of seconds"),
            "{wrong}: {said}"
        );
        assert_eq!(called, "", "{wrong}: no test runs");
    }
}

// The page's tests named are run by `ci/fast_page_tests.py` (which has tests of its own), given the names the command of
// the Rust tests left (`others`), the results' directory and the page's directory, and only where it left any: a
// request of Rust tests alone runs nothing of the page. The command is stood in for by a `python3` that keeps what it
// was given. Under bash: a few milliseconds.
#[test]
fn the_page_step_runs_the_page_command_on_the_names_the_rust_command_left() {
    let text = workflow("fast.yml");
    let test = under(&block(&text, "jobs"), "test");
    let step = (test.iter()).position(|l| l.trim() == "- name: Test the page");
    let condition = test[step.expect("the step of the page's tests") + 1].trim();
    assert_eq!(
        condition,
        "if: ${{ !cancelled() && steps.rust.outputs.others == 'true' }}"
    );
    let script = fast_script("ci/fast_page_tests.py");
    let dir = tempfile::tempdir().expect("a directory");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        format!("python3() {{ echo \"$*\" >> '{}'; }}\n", calls.display()),
    )
    .expect("the stub");
    let temp = dir.path().join("temp");
    let env = [
        ("BASH_ENV", stub.to_str().expect("a path")),
        ("RUNNER_TEMP", temp.to_str().expect("a path")),
    ];
    run_script(&script, dir.path(), &env);
    let t = temp.display();
    assert_eq!(
        read(&calls),
        format!("-I ci/fast_page_tests.py --tests {t}/names/others --results {t}/test-results/test --root client\n")
    );
}

// The fast lint measures the change against the commit `take` gives (LINT_BASE), and with none checks everything, and
// writes the seconds of its steps under the runner's temporary directory, where the job uploads them from. The command
// is stood in for by a `python3` that keeps what it was given. Under bash: a few milliseconds.
#[test]
fn the_fast_lint_is_measured_against_the_base_take_gives_and_without_one_checks_everything() {
    let script = script_of("fast.yml", "LINT_BASE");
    let dir = tempfile::tempdir().expect("a directory");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        format!(
            "python3() {{ echo \"$*\" >> '{}'; }}\nrustc() {{ :; }}\n",
            calls.display()
        ),
    )
    .expect("the stub");
    let base = "0123456789abcdef0123456789abcdef01234567";
    let temp = dir.path().join("temp");
    let t = temp.display();
    for (given, asked) in [
        (
            base,
            format!("-I ci/fast_lint.py --results {t}/lint-results/lint --base {base}\n"),
        ),
        ("", format!("-I ci/fast_lint.py --results {t}/lint-results/lint\n")),
    ] {
        std::fs::write(&calls, "").expect("the calls");
        let env = [
            ("BASH_ENV", stub.to_str().expect("a path")),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("LINT_BASE", given),
        ];
        run_script(&script, dir.path(), &env);
        assert_eq!(read(&calls), asked);
    }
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

/// What a results file says of the machine in its root's properties, and the file without them.
fn split_machine(text: &str) -> (Option<String>, String) {
    const OPEN: &str = "<properties><property name=\"machine\" value=\"";
    const CLOSE: &str = "\"/></properties>";
    let Some(start) = text.find(OPEN) else {
        return (None, text.to_string());
    };
    let from = start + OPEN.len();
    let end = from + text[from..].find(CLOSE).expect("the properties are closed");
    (
        Some(text[from..end].to_string()),
        format!("{}{}", &text[..start], &text[end + CLOSE.len()..]),
    )
}

// The jobs that run no tests of their own name their results by what they found. `page` writes results only where a
// step of its own failed, which it says as a suite of its name with an error naming the step. `tree` always writes a
// file, so that a run of only the design tree has results the engine reads: a suite of its name with no test in it where
// its steps passed, and an error naming the first step that failed where one did, which the engine reads as a unit not
// built and not as a test that failed, which it would run again by name. `tree` runs on a machine of GitHub's, so its
// file also says the machine in a property of its root: the processor and the image the runner names. Run under bash: a
// few milliseconds.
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
        let env = [
            ("JOB", job),
            ("RESULTS", results.as_str()),
            ("STEPS", &steps(failed)),
            ("ImageOS", "ubuntu24"),
            ("ImageVersion", "20261101.1"),
        ];
        run_script(script, dir.path(), &env);
        file.exists().then(|| split_machine(&read(&file)))
    };
    let (machine, file) = named(&tree, "tree", None).expect("the tree job's file");
    assert_eq!(
        file, "<testsuites><testsuite name=\"tree\"/></testsuites>\n",
        "the tree job's steps passed"
    );
    let machine = machine.expect("the tree job says the machine it ran on");
    let (processor, image) = machine.split_once(", ").expect("the processor and the image");
    assert_eq!(image, "ubuntu24 20261101.1", "the image the runner names");
    assert!(
        !processor.is_empty()
            && processor
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " ._()-".contains(c)),
        "the processor, in characters an attribute holds as they are: {processor:?}"
    );
    for failed in [
        "Check out the commit",
        "Citations of the documents",
        "Test the citations' check",
    ] {
        let error = format!(
            "<testsuites><testsuite name=\"tree\"><error message=\"the step {failed} of the job failed\"/></testsuite></testsuites>\n"
        );
        let (machine, file) = named(&tree, "tree", Some(failed)).expect("the tree job's file");
        assert_eq!((machine.is_some(), file), (true, error.clone()), "{failed}");
        assert_eq!(
            named(&page, "page", Some(failed)),
            Some((None, error.replace("\"tree\"", "\"page\""))),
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
    for held in [name, "build.yml", "wf-agents install", "gh run download"] {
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
        ("whole-rebuild.yml", 6),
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

/// A workspace as the measure workflow's job has it: `candidate/`, a repository of two commits checked out at the
/// second, and `harness/ci/measure.py`, this repository's harness. The commit the work began from has the measurement
/// `seen`; the work's commit changes the file `version` the measurements read and adds the measurement `added`. Each
/// measurement measures the pieces `one` and `two`, writes the metric `seconds` of each, and writes, to a file of the
/// runner's temporary directory named as it is, a line for each run: its phase, its side, the `version` of the
/// checkout it runs in, and its round and piece where it has them, so that what is written says where and when each
/// ran.
fn measure_workspace(dir: &Path) -> (PathBuf, String, String) {
    let candidate = dir.join("candidate");
    std::fs::create_dir_all(candidate.join("measure")).expect("a directory");
    std::fs::create_dir_all(dir.join("harness/ci")).expect("a directory");
    let harness = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ci/measure.py");
    std::fs::copy(&harness, dir.join("harness/ci/measure.py")).expect("the harness");
    let git = |args: &[&str]| {
        let ended = Command::new("git")
            .args(["-c", "user.name=Someone", "-c", "user.email=someone@example.com"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(&candidate)
            .output()
            .expect("git starts");
        let said = String::from_utf8_lossy(&ended.stderr);
        assert!(ended.status.success(), "git {args:?}: {said}");
        String::from_utf8_lossy(&ended.stdout).trim().to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    let writes = |name: &str| {
        format!(
            "echo $MEASURE_PHASE $MEASURE_SIDE $(cat version) ${{MEASURE_ROUND:-}} ${{MEASURE_PIECE:-}} >> \
             \"$RUNNER_TEMP/{name}\"\n\
             case $MEASURE_PHASE in pieces) printf 'one\\ntwo\\n' >> \"$MEASURE_ROWS\" ;; \
             time) echo seconds,1.5 >> \"$MEASURE_ROWS\" ;; esac\n"
        )
    };
    std::fs::write(candidate.join("measure/seen"), writes("seen")).expect("a measurement");
    std::fs::write(candidate.join("version"), "base\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Base"]);
    let base = git(&["rev-parse", "HEAD"]);
    std::fs::write(candidate.join("measure/added"), writes("added")).expect("a measurement");
    std::fs::write(candidate.join("version"), "candidate\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Candidate"]);
    let commit = git(&["rev-parse", "HEAD"]);
    (dir.to_path_buf(), base, commit)
}

// The measure workflow's steps, run one after another as GitHub runs them, on a workspace of two commits, with the
// harness this repository has. The step that makes the checkouts makes the scratch directory in the runner's temporary
// directory, which the runner empties as each job begins and ends, and tells the later steps where it is; the prepare
// step asks the measurement for its pieces and runs it once in each checkout for the pieces the slice names; the
// step that times, given no `gate`, takes none (the machine is the engine's, which sent no other run there) and times the
// slice's rounds of those pieces in the three checkouts, by the work's own file of that name in each, so that a
// measurement the work adds is timed in the checkout that lacks it; it writes `measurement.csv`, a row for each round,
// piece and side. The last step takes the checkouts away. What the harness does with the times is the
// harness's own tests' (`ci/measure_test.py`); this is the one run of the workflow's shell before main runs it. Two
// rounds of one piece of a measurement that does nothing: about a second.
#[test]
fn the_measure_workflow_prepares_then_times_each_measurement_in_three_checkouts_taking_no_gate_where_none_is_given() {
    let dir = tempfile::tempdir().expect("a directory");
    let (workspace, base, commit) = measure_workspace(&dir.path().join("work"));
    let candidate = workspace.join("candidate");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    let github_env = temp.join("github-env");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let mut env: Vec<(&str, String)> = vec![
        ("RUNNER_TEMP", path(&temp)),
        ("HOME", path(&home)),
        ("GITHUB_ENV", path(&github_env)),
        ("RUNNER_NAME", "nuc".into()),
        ("FIRST", "7".into()),
        ("ROUNDS", "2".into()),
        ("PIECES", "two".into()),
        ("COMMIT", commit.clone()),
        ("BASE", base.clone()),
        ("MEASURE", "added".into()),
        ("ARGUMENTS", String::new()),
        ("GATE", String::new()),
    ];
    let run = |marker: &str, dir: &Path, env: &[(&str, String)]| {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        try_script(&script_of("measure.yml", marker), dir, &env)
    };

    let (ok, said) = run("git worktree add", &candidate, &env);
    assert!(ok, "{said}");
    let scratch = temp.join("scratch");
    assert!(scratch.is_dir() && temp.join("base").is_dir() && temp.join("twin").is_dir());
    assert_eq!(read(&github_env), format!("SCRATCH={}\n", path(&scratch)));
    env.push(("SCRATCH", path(&scratch)));

    let (ok, said) = run("measure.py prepare", &workspace, &env);
    assert!(ok, "{said}");
    let pieces = "pieces candidate candidate\n";
    let prepared = format!("{pieces}prepare base base\nprepare twin base\nprepare candidate candidate\n");
    assert_eq!(read(&temp.join("added")), prepared);

    // The machine has no gate, and none is asked for: the step that times runs.
    let csv = temp.join("measurement/measurement.csv");
    assert!(!home.join(".wf-agents-runner").exists(), "the machine has no gate");
    let (ok, said) = run("measure.py time", &workspace, &env);
    assert!(ok, "{said}");
    assert!(!temp.join("gate").exists(), "no gate was taken");
    // Rounds 7 and 8 of the piece `two`, the sides' order rotated by the round's number.
    let timed = "time base base 7 two\ntime twin base 7 two\ntime candidate candidate 7 two\n\
                 time twin base 8 two\ntime candidate candidate 8 two\ntime base base 8 two\n";
    assert_eq!(read(&temp.join("added")), format!("{prepared}{pieces}{timed}"));
    assert!(!temp.join("seen").exists(), "only the measurement named ran");
    let table = read(&csv);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines[0], "side,round,piece,took,seconds");
    let rows: Vec<String> = lines[1..]
        .iter()
        .map(|l| {
            let values: Vec<&str> = l.split(',').collect();
            assert_eq!(values.len(), 5, "{table}");
            assert!(values[3].parse::<f64>().is_ok_and(|took| took > 0.0), "{table}");
            format!("{},{},{},{}", values[0], values[1], values[2], values[4])
        })
        .collect();
    assert_eq!(
        rows,
        [
            "base,7,two,1.5",
            "twin,7,two,1.5",
            "candidate,7,two,1.5",
            "twin,8,two,1.5",
            "candidate,8,two,1.5",
            "base,8,two,1.5"
        ],
        "{table}"
    );

    let (ok, said) = run("git worktree remove", &candidate, &env);
    assert!(ok, "{said}");
    assert!(!temp.join("base").exists() && !temp.join("twin").exists());
}

// The measure workflow's step that times, given `gate`, which a measurement's declaration gives as `yes` exactly where
// it runs elsewhere than the engine-only NUC (`each_declared_measurement_is_given_and_read_as_its_workflow_takes_and_uploads_it`):
// as `yes`, the step takes the machine's gate before it starts the harness, so after the prepare step, a step before it,
// and before the first timed run; where the machine has no gate it fails naming the guide that says how to install one,
// and starts nothing; empty, it takes none though the machine has one; any other value fails. The step is run under bash
// with a stand-in harness and a stand-in gate, each of which writes down that it ran. Milliseconds of bash and python.
#[test]
fn the_measure_workflows_step_that_times_takes_the_gate_before_the_harness_exactly_where_it_is_given_yes() {
    let dir = tempfile::tempdir().expect("a directory");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home, &dir.path().join("harness/ci")] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    std::fs::write(
        dir.path().join("harness/ci/measure.py"),
        "import os\nopen(os.environ['RUNNER_TEMP'] + '/order', 'a').write('timed\\n')\n",
    )
    .expect("the harness");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let script = script_of("measure.yml", "measure.py time");
    let run = |gate: &str| {
        let env = [
            ("RUNNER_TEMP", path(&temp)),
            ("HOME", path(&home)),
            ("SCRATCH", path(&temp.join("scratch"))),
            ("MEASURE", "seen".to_string()),
            ("ARGUMENTS", String::new()),
            ("PIECES", String::new()),
            ("FIRST", "1".to_string()),
            ("ROUNDS", "1".to_string()),
            ("GATE", gate.to_string()),
        ];
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        try_script(&script, dir.path(), &env)
    };
    let order = temp.join("order");
    for (gate, why) in [
        ("yes", "the machine has no measurement gate: docs/installing.md"),
        ("maybe", "gate is maybe, and is yes or empty"),
    ] {
        let (ok, said) = run(gate);
        assert!(!ok && said.contains(why), "gate {gate:?}: {said}");
        assert!(!order.exists(), "gate {gate:?}: the harness was started");
    }
    std::fs::create_dir_all(home.join(".wf-agents-runner")).expect("a directory");
    std::fs::write(
        home.join(".wf-agents-runner/measure-gate.sh"),
        "wait_for_a_quiet_machine() { echo gate taken >> \"$RUNNER_TEMP/order\"; }\n",
    )
    .expect("the gate");
    let (ok, said) = run("");
    assert!(ok, "{said}");
    assert_eq!(read(&order), "timed\n", "no gate is taken where none is given");
    let (ok, said) = run("yes");
    assert!(ok, "{said}");
    assert_eq!(
        read(&order),
        "timed\ngate taken\ntimed\n",
        "the gate is taken before the harness starts"
    );
}

// What the measure workflow refuses before it runs a measurement: a base that is no commit, when it makes the
// checkouts, which leaves none behind; and a name that is no measurement of the commit, or one the shell would read as
// more than a name, when it prepares. Each says why in its own words. Milliseconds of bash and the harness.
#[test]
fn the_measure_workflow_runs_nothing_for_a_base_that_is_no_commit_or_a_name_that_is_no_measurement() {
    let dir = tempfile::tempdir().expect("a directory");
    let (workspace, base, commit) = measure_workspace(&dir.path().join("work"));
    let candidate = workspace.join("candidate");
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(&temp).expect("a directory");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let env = |base: &str, measure: &str| -> Vec<(&'static str, String)> {
        vec![
            ("RUNNER_TEMP", path(&temp)),
            ("SCRATCH", path(&temp.join("scratch"))),
            ("GITHUB_ENV", path(&temp.join("github-env"))),
            ("RUNNER_NAME", "nuc".into()),
            ("FIRST", "1".into()),
            ("ROUNDS", "1".into()),
            ("PIECES", String::new()),
            ("COMMIT", commit.clone()),
            ("BASE", base.into()),
            ("MEASURE", measure.into()),
            ("ARGUMENTS", String::new()),
        ]
    };
    let refused = |marker: &str, dir: &Path, env: Vec<(&'static str, String)>| {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (ok, said) = try_script(&script_of("measure.yml", marker), dir, &env);
        assert!(!ok, "{said}");
        said
    };
    let said = refused("git worktree add", &candidate, env("0123abc", "seen"));
    assert!(said.contains("0123abc is no commit of this repository"), "{said}");
    assert!(!temp.join("base").exists() && !temp.join("twin").exists());
    // With the base's checkouts made, as the workflow makes them before it prepares.
    let made: Vec<(&str, String)> = env(&base, "seen");
    let made: Vec<(&str, &str)> = made.iter().map(|(k, v)| (*k, v.as_str())).collect();
    run_script(&script_of("measure.yml", "git worktree add"), &candidate, &made);
    let said = refused("measure.py prepare", &workspace, env(&base, "nothere"));
    assert!(said.contains("no measurement is named nothere"), "{said}");
    let said = refused("measure.py prepare", &workspace, env(&base, "a;b"));
    assert!(said.contains("a;b is not the name of a measurement"), "{said}");
    assert!(!temp.join("seen").exists(), "a measurement ran");
}

// Each measurement the declaration gives (`[ci.measure.<name>]` of wf-agents.toml) is run by the engine on main's file of
// its workflow, by hand, with the inputs the declaration gives and those an agent sets, and is read from the file of the
// artifact it names; so the declaration and the workflow must say the same, which no run before the merge can show. The
// references: GitHub's `workflow_dispatch` refuses a dispatch that leaves out a required input or gives one the workflow
// does not take; `actions/upload-artifact` puts a single file it is given at the root of the artifact under its own name;
// and the declaration's comment says what each key means (the input that holds `{call}` is the one the run's name
// holds, that of `{commit}` the commit checked out, `too_long` the time the slices of one may take together, which the
// job's limit equals, as measure.yml says). The measure workflow's harness refuses a name with no file `measure/<name>`. Reading two
// files: under a millisecond.
#[test]
fn each_declared_measurement_is_given_and_read_as_its_workflow_takes_and_uploads_it() {
    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let measure = declaration["ci"]
        .get("measure")
        .and_then(toml::Value::as_table)
        .expect("the declaration declares measurements");
    for declared in ["rust-build", "cold-build", "cold-build-ci"] {
        assert!(
            measure.contains_key(declared),
            "{declared} is not declared: {:?}",
            measure.keys().collect::<Vec<_>>()
        );
    }
    let minutes = |limit: &str| -> u64 {
        let (number, unit) = limit.split_at(limit.len() - 1);
        let number: u64 = number.parse().unwrap_or_else(|_| panic!("{limit:?} is no time"));
        match unit {
            "h" => number * 60,
            "m" => number,
            _ => panic!("{limit:?} is no time in hours or minutes"),
        }
    };
    let mut longest: std::collections::BTreeMap<String, u64> = Default::default();
    for (name, declared) in measure {
        let text_of = |key: &str| -> String {
            (declared.get(key).and_then(toml::Value::as_str))
                .unwrap_or_else(|| panic!("{name}: no {key}"))
                .to_string()
        };
        let file = text_of("workflow");
        let text = workflow(&file);
        let given: Vec<(String, String)> = (declared["inputs"].as_table().expect("inputs").iter())
            .map(|(k, v)| (k.clone(), v.as_str().expect("a text").to_string()))
            .collect();
        let open: Vec<String> = (declared.get("open").and_then(toml::Value::as_array))
            .map(|open| open.iter().map(|i| i.as_str().expect("a name").to_string()).collect())
            .unwrap_or_default();

        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let taken_block = under(&dispatch, "inputs");
        let taken = children(&taken_block[1..]);
        for input in given.iter().map(|(k, _)| k).chain(&open) {
            assert!(
                taken.contains(input),
                "{name}: {file} takes no input {input}: {taken:?}"
            );
        }
        for input in &taken {
            let required = under(&taken_block[1..], input)
                .iter()
                .any(|l| l.trim() == "required: true");
            assert!(
                !required || given.iter().any(|(k, _)| k == input),
                "{name}: {file} requires the input {input}, which the declaration does not give"
            );
        }
        let holding = |value: &str| -> String {
            (given.iter().find(|(_, v)| v == value))
                .unwrap_or_else(|| panic!("{name}: no input holds {value}"))
                .0
                .clone()
        };
        let run_name = text.lines().find(|l| l.starts_with("run-name:")).unwrap_or_default();
        let call = format!("inputs.{}", holding("{call}"));
        assert!(
            run_name.contains(&call),
            "{name}: {file}'s {run_name:?} holds no {call}"
        );
        let checkout = format!("ref: ${{{{ inputs.{} }}}}", holding("{commit}"));
        assert!(
            text.lines().any(|l| l.trim() == checkout),
            "{name}: {file} checks out no {checkout:?}"
        );
        if let Some((_, script)) = given.iter().find(|(k, _)| k == "measure") {
            assert!(
                root().join("measure").join(script).is_file(),
                "{name}: no file measure/{script}, which the harness would refuse"
            );
        }
        // The engine empties the engine-only NUC for a slice, and the NUC has no gate (docs/installing.md); every other
        // machine has other jobs, which only the gate holds off. So a measurement takes the gate exactly where it runs
        // on another machine, and one declaration cannot run both on the NUC and elsewhere. The installation names the
        // NUC engine-only and the declaration gives `gate`, so this rule holds the two to agree.
        let runners: Vec<&str> = (declared["runners"].as_array().expect("runners").iter())
            .map(|r| r.as_str().expect("a machine"))
            .collect();
        let gate = given.iter().find(|(k, _)| k == "gate").map(|(_, v)| v.as_str());
        let on_the_nuc = runners.iter().filter(|r| **r == "nuc").count();
        assert!(
            on_the_nuc == 0 || on_the_nuc == runners.len(),
            "{name}: runs on {runners:?}, the NUC and other machines, which one gate input cannot serve"
        );
        assert_eq!(
            gate,
            (on_the_nuc == 0).then_some("yes"),
            "{name}: runs on {runners:?}, and gives gate {gate:?}: `gate = \"yes\"` exactly where it runs elsewhere than the NUC"
        );

        let jobs = block(&text, "jobs");
        let runs_on: Vec<&str> = (jobs.iter().copied())
            .filter(|l| l.trim().starts_with("runs-on:"))
            .collect();
        // The machine the engine picked, given in the input that holds `{runner}`, which the jobs run on.
        let runner_input = format!("inputs.{}", holding("{runner}"));
        assert!(
            !runs_on.is_empty() && runs_on.iter().all(|l| l.contains(&runner_input)),
            "{name}: {file} runs on {runs_on:?}, not on the machine given in {runner_input}"
        );
        assert!(
            run_name.contains(" on ") && run_name.contains(&runner_input),
            "{name}: {file}'s {run_name:?} holds no {runner_input}"
        );
        // The step that uploads, up to the next step.
        let at = (jobs.iter())
            .position(|l| l.contains("actions/upload-artifact@"))
            .unwrap_or_else(|| panic!("{name}: {file} uploads no artifact"));
        let step: Vec<&str> = (jobs[at + 1..].iter().copied())
            .take_while(|l| !l.trim_start().starts_with("- "))
            .collect();
        let value = |key: &str| -> String {
            (step.iter())
                .find_map(|l| l.trim().strip_prefix(key))
                .unwrap_or_else(|| panic!("{name}: the upload of {file} has no {key}"))
                .trim()
                .to_string()
        };
        assert_eq!(value("name:"), text_of("artifact"), "{name}: the artifact");
        let path = value("path:");
        let csv = text_of("file");
        assert!(
            path.ends_with(&format!("/{csv}")),
            "{name}: {file} uploads {path}, whose file is not {csv}"
        );
        let written = path.replace("${{ runner.temp }}", "$RUNNER_TEMP");
        let times = script_of(&file, "--out");
        assert!(
            times.contains(&format!("--out \"{written}\"")),
            "{name}: the harness does not write {written}: {times}"
        );
        let limit = longest.entry(file).or_default();
        *limit = (*limit).max(minutes(&text_of("too_long")));
    }
    for (file, limit) in longest {
        let text = workflow(&file);
        let timeout: Vec<&str> = (block(&text, "jobs").into_iter())
            .filter_map(|l| l.trim().strip_prefix("timeout-minutes:"))
            .map(str::trim)
            .collect();
        assert_eq!(
            timeout,
            [limit.to_string()],
            "{file}: the job's limit is not the longest too_long of its measurements"
        );
    }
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
    assert_eq!(names(&ci["nightly"]["workflows"]), ["nightly.yml", "whole-rebuild.yml"]);
    assert!(
        names(&ci["full"]["workflows"]).iter().all(|w| w != "nightly.yml"),
        "the full workflow is not the nightly one"
    );
    assert!(root().join(".github/workflows/nightly.yml").is_file());
}

// The whole-rebuild workflow is what the engine reads as a nightly workflow that reports the seconds of the steps it
// measured: declared so beside the other, run on a schedule and by hand, one run at a time, on the build machine, with
// one job named for the directory the script writes its files in; it names the step that says the run measured exactly
// as the script looks for it, takes the machine's gate once, in that step and only where there is a commit to measure,
// and uploads the artifact the engine reads, also where the run failed. The step is run under bash with a gate and a
// program of the workflow's own that only write down what they were asked, with no commit, with commits and no gate, and
// with commits and a gate. Milliseconds of bash.
#[test]
fn the_whole_rebuild_workflow_takes_the_gate_once_in_the_step_it_names_measure_and_only_where_a_commit_is_to_be_measured()
 {
    let text = workflow("whole-rebuild.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["schedule", "workflow_dispatch"]);
    let cron: Vec<&str> = (under(&on, "schedule").iter())
        .filter_map(|l| l.trim().strip_prefix("- cron:"))
        .map(|c| c.trim().trim_matches('\''))
        .collect();
    assert_eq!(cron.len(), 1, "one schedule: {cron:?}");
    let fields: Vec<&str> = cron[0].split(' ').collect();
    assert!(
        fields.len() == 5
            && fields[0] != "0"
            && fields[1..]
                .iter()
                .all(|f| f.chars().all(|c| c == '*' || c.is_ascii_digit())),
        "a schedule once a day, off the top of the hour: {cron:?}"
    );
    assert_eq!(
        children(&block(&text, "jobs")),
        ["whole-rebuild"],
        "the job is named for its directory"
    );
    let concurrency = block(&text, "concurrency");
    assert!(
        concurrency.contains(&"  group: whole-rebuild") && concurrency.contains(&"  cancel-in-progress: false"),
        "one run at a time, none cancelled by the next: {concurrency:?}"
    );
    // The step `prepare` reads this workflow's runs and their jobs.
    assert!(block(&text, "permissions").contains(&"  actions: read"));
    assert!(
        text.contains("    runs-on: [self-hosted, 14900k]"),
        "it runs on the build machine"
    );

    // What the program of the workflow looks for is what the workflow is.
    let program = read(&root().join("ci/whole_rebuild_nightly.py"));
    for pair in [
        "WORKFLOW = \"whole-rebuild.yml\"",
        "JOB = \"whole-rebuild\"",
        "MEASURE_STEP = \"measure\"",
    ] {
        assert!(program.contains(pair), "ci/whole_rebuild_nightly.py lacks {pair}");
    }
    let named: Vec<&str> = text.lines().filter(|l| l.trim() == "- name: measure").collect();
    assert_eq!(
        named.len(),
        1,
        "exactly one step is named measure, which says the run measured"
    );
    assert_eq!(
        text.matches("wait_for_a_quiet_machine").count(),
        1,
        "the gate is taken once"
    );
    assert!(text.contains("        if: ${{ steps.prepare.outcome == 'success' }}"));
    assert!(text.contains("name: test-results") && text.contains("if: ${{ !cancelled() }}"));

    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let nightly = &declaration["ci"]["nightly"];
    let names = |key: &str| -> Vec<String> {
        (nightly[key].as_array().expect("a list").iter())
            .map(|w| w.as_str().expect("a name").to_string())
            .collect()
    };
    assert_eq!(names("step_seconds"), ["whole-rebuild.yml"]);
    assert!(names("workflows").contains(&"whole-rebuild.yml".to_string()));
    assert!(root().join(".github/workflows/whole-rebuild.yml").is_file());

    let script = script_of("whole-rebuild.yml", "wait_for_a_quiet_machine");
    let dir = tempfile::tempdir().expect("a directory");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home, &dir.path().join("ci")] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    // The program of the workflow, which writes down what it was asked, and the gate, which writes down it was taken.
    std::fs::write(
        dir.path().join("ci/whole_rebuild_nightly.py"),
        "import os, sys\nopen(os.environ['RUNNER_TEMP'] + '/order', 'a').write(' '.join(sys.argv[1:]) + '\\n')\n",
    )
    .expect("the program");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let (temp_dir, home_dir) = (path(&temp), path(&home));
    let scratch = path(&dir.path().join("scratch"));
    let env_for = |commits: &'static str| -> Vec<(&'static str, String)> {
        vec![
            ("RUNNER_TEMP", temp_dir.clone()),
            ("HOME", home_dir.clone()),
            ("SCRATCH", scratch.clone()),
            ("MEASURE_CORE", "2".into()),
            ("COMMITS", commits.into()),
        ]
    };
    let run = |commits: &'static str| {
        let env = env_for(commits);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        try_script(&script, dir.path(), &env)
    };
    let measured = format!("measure --scratch {scratch} --out {temp_dir}/results --core 2\n");

    // No commit to measure, and no gate on the machine: nothing is waited for, and the program is run.
    let (ok, said) = run("0");
    assert!(ok, "{said}");
    assert_eq!(read(&temp.join("order")), measured);
    std::fs::remove_file(temp.join("order")).expect("the record");
    // Commits, and no gate: nothing is measured, and the machine's lack is said.
    let (ok, said) = run("3");
    assert!(
        !ok && said.contains("the machine has no measurement gate: docs/installing.md"),
        "{said}"
    );
    assert!(!temp.join("order").exists(), "nothing was measured without the gate");
    // Commits, and a gate: taken, and then the program is run.
    std::fs::create_dir_all(home.join(".wf-agents-runner")).expect("a directory");
    std::fs::write(
        home.join(".wf-agents-runner/measure-gate.sh"),
        "wait_for_a_quiet_machine() { echo taken >> \"$RUNNER_TEMP/order\"; }\n",
    )
    .expect("the gate");
    let (ok, said) = run("3");
    assert!(ok, "{said}");
    assert_eq!(read(&temp.join("order")), format!("taken\n{measured}"));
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
// matches while another does not is not taken for the group's. A file of groups that cannot be read fails it. The tests
// the filtersets match are written, each as its binary's id and its name after a tab, in the file the engine reads as
// the tests of the groups.
#[test]
fn the_test_job_fails_a_filterset_of_a_group_that_matches_no_test_and_says_which() {
    let step = script_of("ci.yml", "nightly_groups.py selectors");
    let run = |groups: &str, matching: &str| {
        let dir = with_groups(groups);
        let calls = dir.path().join("calls");
        let cargo = dir.path().join("cargo.sh");
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        // `cargo nextest list` prints the listing of every test it knows, each marked as the filterset it is given matches
        // it or not: here, the one test `a_test` of `binary::test` matches where the text of the call holds `matching`,
        // and `other` of it never does.
        let listing = |status: &str| {
            format!(
                r#"{{"rust-suites":{{"binary::test":{{"binary-id":"binary::test","testcases":{{
                "a_test":{{"ignored":false,"filter-match":{{"status":"{status}"}}}},
                "other":{{"ignored":false,"filter-match":{{"status":"mismatch"}}}}}}}}}}}}"#
            )
        };
        for status in ["matches", "mismatch"] {
            std::fs::write(dir.path().join(format!("{status}.json")), listing(status)).unwrap();
        }
        std::fs::write(
            &cargo,
            format!(
                "cargo() {{\n  echo \"$*\" >> '{0}'\n  status=mismatch\n  case \"$*\" in *'{1}'*) status=matches ;; esac\n  \
                 cat \"{2}/$status.json\"\n}}\n",
                calls.display(),
                matching,
                dir.path().display()
            ),
        )
        .unwrap();
        let temp = dir.path().join("temp");
        let env = [
            ("BASH_ENV", cargo.to_str().unwrap()),
            ("RUNNER_TEMP", temp.to_str().unwrap()),
        ];
        let (ok, said) = try_script(&as_a_step(&step), dir.path(), &env);
        let listed = temp.join("rust-nightly-tests.txt");
        let listed = if listed.exists() { read(&listed) } else { String::new() };
        (
            ok,
            said,
            if calls.exists() { read(&calls) } else { String::new() },
            listed,
        )
    };
    // `test(=slow)` also begins `test(=slower)`, so the stand-in names a word that tells them apart.
    let (ok, said, calls, listed) = run(GROUPS, "(=slow");
    assert!(ok, "every filterset matches a test: {said}");
    assert_eq!(calls.lines().count(), 2, "each filterset is looked at: {calls}");
    assert_eq!(
        listed, "binary::test\ta_test\nbinary::test\ta_test\n",
        "the test each filterset matches is listed, and the one no filterset matches is not: {listed:?}"
    );
    let (ok, said, calls, listed) = run(GROUPS, "slower)");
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
    assert_eq!(
        listed, "binary::test\ta_test\n",
        "the one that matches is listed: {listed:?}"
    );
    for call in calls.lines() {
        assert!(call.starts_with("nextest list "), "{call}");
        assert!(
            call.contains("--message-format json") && call.contains(" -E "),
            "{call}"
        );
    }
    let (ok, said, calls, listed) = run("[group", "x");
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
    assert_eq!(calls, "", "no filterset is looked at where the file cannot be read");
    assert_eq!(listed, "", "no test is listed where the file cannot be read");
}

/// A repository with the groups' script and this file of groups, and in it the directory of the page and a temporary
/// directory, where a step of the page's job runs and writes.
fn page_and_temp(groups: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = with_groups(groups);
    let (client, temp) = (dir.path().join("client"), dir.path().join("temp"));
    std::fs::create_dir_all(&client).unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    (dir, client, temp)
}

// The page files of the groups are written one to a line, in the file the engine reads as the tests of the groups, from
// the directory of the page, which is where the job's steps run.
#[test]
fn the_page_job_lists_the_page_files_of_the_groups_for_the_engine() {
    let step = script_of("ci.yml", "nightly_groups.py page-files");
    let (_dir, client, temp) = page_and_temp(GROUPS);
    let env = [("RUNNER_TEMP", temp.to_str().unwrap())];
    run_script(&as_a_step(&step), &client, &env);
    assert_eq!(read(&temp.join("page-nightly-tests.txt")), "src/b.browser.test.tsx\n");
}

// Where the file of groups cannot be read the step fails, and does not leave an empty list as if no group held a test.
#[test]
fn the_page_job_fails_where_the_groups_cannot_be_read() {
    let step = script_of("ci.yml", "nightly_groups.py page-files");
    let (_dir, client, temp) = page_and_temp("[group");
    let env = [("RUNNER_TEMP", temp.to_str().unwrap())];
    let (ok, said) = try_script(&as_a_step(&step), &client, &env);
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
}

// The two files that list the tests of the groups are uploaded as artifacts the merge in `check` takes (`junit-*`), from
// the places the steps write them, each by a job whose own results are another artifact's, and in names the engine reads
// them by (`nightly-tests.txt`, which `crates/carry/src/host/github/results.rs` holds): an upload of another path, or an
// artifact the merge leaves out, leaves every test of a group to be judged as new.
#[test]
fn the_files_that_list_the_tests_of_the_groups_are_uploaded_into_the_results_the_engine_reads() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    for (job, artifact, file) in [
        ("test", "junit-nightly-rust", "rust-nightly-tests.txt"),
        ("page-tests", "junit-nightly-page", "page-nightly-tests.txt"),
    ] {
        let lines = under(&jobs, job);
        let upload = lines
            .iter()
            .position(|l| l.trim() == format!("name: {artifact}"))
            .unwrap_or_else(|| panic!("{job}: no upload of {artifact}"));
        let path = lines[upload..]
            .iter()
            .find(|l| l.trim().starts_with("path:"))
            .unwrap_or_else(|| panic!("{job}: {artifact} has no path"));
        assert_eq!(path.trim(), format!("path: ${{{{ runner.temp }}}}/{file}"), "{job}");
        assert!(
            file.ends_with("nightly-tests.txt") && artifact.starts_with("junit-"),
            "{job}"
        );
        let written = lines.join("\n");
        assert!(
            written.contains(&format!("\"$RUNNER_TEMP/{file}\"")),
            "{job} writes no {file}"
        );
    }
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
///
/// Bubblewrap is stood in for by a script of the same name first on the path: the tests run in a box of the check
/// before a merge, and no box can be made inside a box. The stand-in keeps its arguments and runs the command after
/// `--` where the box would show it, in the directory bound under the path it is bound at, with no mount of its own;
/// with `BWRAP_REFUSES` set, it refuses, saying that.
#[cfg(target_os = "linux")]
mod work_build {
    use std::fs::{File, create_dir_all, write};
    use std::os::unix::fs::MetadataExt;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant, SystemTime};

    use super::{read, root};

    /// What a test waits for it waits for up to this long, which costs nothing once it holds.
    const A_MINUTE: Duration = Duration::from_secs(60);

    struct Machine {
        dir: tempfile::TempDir,
    }

    impl Machine {
        /// A machine whose runners have kept nothing, and the repository, `owner/repository` on the host. It stands in the
        /// test's own target directory, which is where the jobs' builds are and so on a file system that clones files.
        fn new() -> Machine {
            Machine::in_dir(tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap())
        }

        /// The same on a file system that cannot clone files: Linux's tmpfs.
        fn where_files_cannot_be_cloned() -> Machine {
            Machine::in_dir(tempfile::tempdir_in("/dev/shm").expect("/dev/shm, a tmpfs, to stand the machine in"))
        }

        fn in_dir(dir: tempfile::TempDir) -> Machine {
            let machine = Machine { dir };
            create_dir_all(machine.repository()).unwrap();
            create_dir_all(machine.builds()).unwrap();
            create_dir_all(machine.dir.path().join("bin")).unwrap();
            let bwrap = machine.dir.path().join("bin/bwrap");
            write(&bwrap, BWRAP).unwrap();
            std::fs::set_permissions(&bwrap, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
            machine.git(&machine.repository(), &["init", "-q"]);
            machine
        }

        /// What the stand-in for bubblewrap was asked, one call a line.
        fn boxes(&self) -> String {
            std::fs::read_to_string(self.dir.path().join("bwrap-calls")).unwrap_or_default()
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

        fn git(&self, dir: &Path, args: &[&str]) -> String {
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
            self.commit_saying(files, "A change")
        }

        /// A commit of the repository that writes these files, with this message.
        fn commit_saying(&self, files: &[(&str, &str)], message: &str) -> String {
            for (file, text) in files {
                write(self.repository().join(file), text).unwrap();
            }
            self.git(&self.repository(), &["add", "."]);
            self.git(&self.repository(), &["commit", "-q", "-m", message]);
            self.git(&self.repository(), &["rev-parse", "HEAD"])
        }

        /// Writes a file of a directory, with its directories, at a time.
        fn put(&self, dir: &Path, file: &str, text: &str, at: SystemTime) {
            create_dir_all(dir.join(file).parent().unwrap()).unwrap();
            write(dir.join(file), text).unwrap();
            let written = File::options().write(true).open(dir.join(file)).unwrap();
            written.set_modified(at).unwrap();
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
                .env("BWRAP_CALLS", self.dir.path().join("bwrap-calls"))
                .env(
                    "PATH",
                    format!(
                        "{}:{}",
                        self.dir.path().join("bin").display(),
                        std::env::var("PATH").expect("a path")
                    ),
                )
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
        fn taken(&self, job: &str) -> PathBuf {
            PathBuf::from(self.given(job, "CHECKOUT").expect("the job's checkout"))
        }

        /// A variable `take` gives the job's later steps.
        fn given(&self, job: &str, name: &str) -> Option<String> {
            let env = read(&self.job(job).join("env"));
            let line = env.lines().rev().find(|l| l.starts_with(&format!("{name}=")))?;
            Some(line[name.len() + 1..].to_string())
        }

        /// A directory for the tests, as a job left it at the repository's last commit.
        fn checkout(&self, name: &str) -> PathBuf {
            let dir = self.builds().join(name).join("test");
            let (from, to) = (self.repository(), dir.display().to_string());
            self.git(&self.builds(), &["clone", "-q", &from.display().to_string(), &to]);
            dir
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

    /// The stand-in for bubblewrap (see the module's comment).
    const BWRAP: &str = r#"#!/bin/bash
printf '%s\n' "$*" >> "$BWRAP_CALLS"
if [ -n "${BWRAP_REFUSES:-}" ]; then echo "bwrap: $BWRAP_REFUSES" >&2; exit 1; fi
from="" to="" dir=$PWD
while [ "$1" != -- ]; do
  case $1 in
  --bind) from=$2 to=$3; shift 3 ;;
  --dev-bind) shift 3 ;;
  --chdir) dir=$2; shift 2 ;;
  *) echo "bwrap: $1 is not stood in for" >&2; exit 2 ;;
  esac
done
shift
case $dir in "$to"|"$to"/*) [ -z "$to" ] || dir=$from${dir#"$to"} ;; esac
cd "$dir" && exec "$@"
"#;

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

    /// What a file holds, when it was changed and who may write it: what a work must leave of main's as it was.
    fn state(dir: &Path, file: &str) -> (Vec<u8>, SystemTime, u32) {
        let meta = dir.join(file).metadata().unwrap();
        (
            std::fs::read(dir.join(file)).unwrap(),
            meta.modified().unwrap(),
            meta.mode(),
        )
    }

    /// An object of the directory's git repository, as a path from the directory.
    fn an_object(dir: &Path) -> String {
        let objects = dir.join(".git/objects");
        let sub = (std::fs::read_dir(&objects).unwrap().flatten())
            .find(|e| e.file_name().len() == 2)
            .expect("an object's directory");
        let object = std::fs::read_dir(sub.path())
            .unwrap()
            .flatten()
            .next()
            .expect("an object");
        object.path().strip_prefix(dir).unwrap().to_str().unwrap().to_string()
    }

    /// Files of a build of main's, of the kinds a tool writes into where they stand, replaces by a new file, or gives a
    /// new time: libraries, cargo's records, rustc's caches, the page's packages.
    const BUILT: [&str; 6] = [
        "target/ci/deps/libdependency-1.rlib",
        "target/ci/deps/libdependency-1.d",
        "target/ci/incremental/all-3/s-4/query-cache.bin",
        "target/ci/incremental/all-3/s-4/metadata.rmeta",
        "target/ci/.fingerprint/dependency-1/invoked.timestamp",
        "client/node_modules/package/index.js",
    ];

    // A new work's directory is a copy of main's at the commit: its checkout, its origin, the page's dependencies and
    // cargo's whole build, each file with the time it has in main's, by which cargo takes it for built, and a file of its
    // own: a clone, whose writes are the work's alone (the next test). Main's directory is made as its job makes it, by
    // the script: a clone of it once checked out the branch the script fetches into, and git then refused every fetch of
    // the new work.
    #[test]
    fn a_new_work_starts_as_a_copy_of_mains_whole_build() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        // What main's build makes, while its job holds the directory.
        machine.run("main", &["take", "main", "test", &commit]);
        let main = machine.builds().join("main/test");
        let long_ago = SystemTime::now() - Duration::from_secs(1000);
        for file in BUILT {
            machine.put(&main, file, "main's", long_ago);
        }
        File::options()
            .write(true)
            .open(main.join("source"))
            .unwrap()
            .set_modified(long_ago)
            .unwrap();
        machine.run("main", &["release", "test"]);
        machine.run("tests", &["take", "205", "test", &commit]);
        let work = machine.taken("tests");
        assert_eq!(work, machine.builds().join("205/test"));
        assert_eq!(read(&work.join("source")), "one");
        assert_eq!(read(&work.join(".git/HEAD")).trim(), commit);
        let origin = format!("url = {}\n", machine.repository().display());
        assert!(read(&work.join(".git/config")).contains(&origin));
        let inode = |dir: &Path, file: &str| dir.join(file).metadata().unwrap().ino();
        for file in BUILT.iter().chain(&["source"]) {
            assert_eq!(state(&work, file), state(&main, file), "{file} is not main's");
            assert_ne!(inode(&work, file), inode(&main, file), "{file} is not the work's own");
        }
        let object = an_object(&main);
        assert_eq!(state(&work, &object).0, state(&main, &object).0, "{object}");
        assert_ne!(inode(&work, &object), inode(&main, &object), "git's objects are shared");
    }

    // Whatever a tool does to a file of the work's directory, main's is as it was: written into where it stands, cut
    // short, given a new time or another mode, or replaced by a new file. A file system that clones keeps the two apart
    // for every kind of file; a copy that shared files would have to know which kinds are only ever replaced.
    #[test]
    fn a_work_that_writes_into_or_replaces_a_file_leaves_mains_as_it_was() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        machine.run("main", &["take", "main", "test", &commit]);
        let main = machine.builds().join("main/test");
        let long_ago = SystemTime::now() - Duration::from_secs(1000);
        for file in BUILT {
            machine.put(&main, file, "main's", long_ago);
        }
        let object = an_object(&main);
        let files: Vec<&str> = BUILT.iter().copied().chain([object.as_str()]).collect();
        let before: Vec<_> = files.iter().map(|file| state(&main, file)).collect();
        machine.run("main", &["release", "test"]);
        machine.run("tests", &["take", "205", "test", &commit]);
        let work = machine.taken("tests");
        let main_is_as_it_was = |what: &str| {
            for (file, before) in files.iter().zip(&before) {
                assert_eq!(&state(&main, file), before, "main's {file} after {what}");
            }
        };
        main_is_as_it_was("the copy");
        for file in &files {
            use std::io::Write as _;
            let path = work.join(file);
            std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o644)).unwrap();
            File::options()
                .append(true)
                .open(&path)
                .unwrap()
                .write_all(b" and the work's")
                .unwrap();
            let written = File::options().write(true).open(&path).unwrap();
            written.set_modified(SystemTime::now()).unwrap();
            written.set_len(3).unwrap();
        }
        main_is_as_it_was("writes where the files stand");
        for file in &files {
            write(work.join("new"), "the work's").unwrap();
            std::fs::rename(work.join("new"), work.join(file)).unwrap();
            assert_eq!(read(&work.join(file)), "the work's");
        }
        main_is_as_it_was("new files in their places");
    }

    // Where the file system cannot clone, a new work's directory is not made, and the job says so: a copy of every file
    // in its place would take the disk and the time that clones are used to save. Nothing of it is left, as the next job
    // of the work would find a directory that is not whole, and main's is as it was.
    #[test]
    fn a_disk_that_cannot_clone_stops_the_take_and_leaves_no_directory() {
        let machine = Machine::where_files_cannot_be_cloned();
        let commit = machine.commit(&[("source", "one")]);
        machine.run("main", &["take", "main", "test", &commit]);
        let main = machine.builds().join("main/test");
        machine.put(&main, BUILT[0], "main's", SystemTime::now() - Duration::from_secs(1000));
        let before = state(&main, BUILT[0]);
        machine.run("main", &["release", "test"]);
        let (ok, said) = machine.said("tests", &["take", "205", "test", &commit]);
        assert!(
            !ok && said.contains("::error::") && said.contains("could not be cloned"),
            "{said}"
        );
        let work = machine.builds().join("205");
        for left in ["test", "test.new", "test.new.from", "test.from"] {
            assert!(!work.join(left).exists(), "{left} was left");
        }
        assert_eq!(state(&main, BUILT[0]), before);
    }

    // A lint job is given, as LINT_BASE, the newest commit of main's its checkout builds on: the merge base of the commit
    // it is moved to and main's head, fetched from main's directory where the checkout lacks it. Every commit of main
    // passed the whole lint. A job of the tests is given none, and nor is a lint with no main's directory.
    #[test]
    fn a_lint_job_is_given_the_commit_of_mains_its_change_is_measured_against() {
        let machine = Machine::new();
        let take = |job: &str, name: &str, role: &str, commit: &str| {
            machine.run(job, &["take", name, role, commit]);
            machine.run(job, &["release", role]);
        };
        let first = machine.commit(&[("source", "one")]);
        take("early", "204", "lint", &first);
        assert_eq!(
            machine.given("early", "LINT_BASE"),
            None,
            "there is no main's directory"
        );
        take("main", "main", "lint", &first);
        let work = machine.commit(&[("work", "the work's")]);
        take("tests", "205", "test", &work);
        assert_eq!(machine.given("tests", "LINT_BASE"), None);
        take("lint", "205", "lint", &work);
        assert_eq!(machine.given("lint", "LINT_BASE"), Some(first.clone()));
        // Main moves on; a work on another line from its first commit, whose checkout lacks main's head.
        let moved = machine.commit(&[("source", "two")]);
        take("main", "main", "lint", &moved);
        machine.git(&machine.repository(), &["checkout", "-q", "-b", "aside", &first]);
        let aside = machine.commit(&[("aside", "the work's")]);
        take("lint", "205", "lint", &aside);
        assert_eq!(machine.given("lint", "LINT_BASE"), Some(first.clone()));
        // Caught up with main, the base is main's head.
        machine.git(&machine.repository(), &["checkout", "-q", "-"]);
        let caught_up = machine.commit(&[("work", "more of the work's")]);
        take("lint", "205", "lint", &caught_up);
        assert_eq!(machine.given("lint", "LINT_BASE"), Some(moved));
    }

    // A work's directory that main has moved on from since it was made is made again from main's before it is moved to a
    // commit that holds main's head, as a work caught up with main does: main's build then holds what main changed, built.
    // It is kept where the commit does not hold main's head, a work not caught up, and where main has not moved since it
    // was made. What the directory was made from is kept beside it.
    #[test]
    fn a_work_caught_up_with_main_is_made_again_from_mains_build() {
        let machine = Machine::new();
        let main_at = |commit: &str| {
            machine.run("main", &["take", "main", "test", commit]);
            machine.run("main", &["release", "test"]);
        };
        let take = |commit: &str| {
            let said = machine.run("tests", &["take", "205", "test", commit]);
            machine.run("tests", &["release", "test"]);
            said
        };
        let work = machine.builds().join("205/test");
        let made_from = || read(&machine.builds().join("205/test.from")).trim().to_string();
        // A file of the work's own build, which a move of the directory to a commit keeps and a new directory lacks.
        let built = work.join("target/the work's own");
        let mark = || {
            create_dir_all(work.join("target")).unwrap();
            write(&built, "").unwrap()
        };
        let marked = || built.exists();
        let first = machine.commit(&[("source", "one")]);
        main_at(&first);
        take(&first);
        assert_eq!(made_from(), first);
        mark();
        let moved = machine.commit(&[("source", "two")]);
        main_at(&moved);
        // A work that has not caught up: its commit is on another line from the first.
        machine.git(&machine.repository(), &["checkout", "-q", "-b", "aside", &first]);
        let aside = machine.commit(&[("aside", "the work's")]);
        let said = take(&aside);
        assert!(marked() && !said.contains("made again"), "{said}");
        machine.git(&machine.repository(), &["checkout", "-q", "-"]);
        let caught_up = machine.commit(&[("work", "the work's")]);
        let said = take(&caught_up);
        assert!(said.contains("made again from main's"), "{said}");
        assert!(!marked(), "the directory was kept");
        assert_eq!(made_from(), moved);
        assert_eq!(read(&work.join(".git/HEAD")).trim(), caught_up);
        mark();
        let later = machine.commit(&[("work", "more of the work's")]);
        let said = take(&later);
        assert!(marked() && !said.contains("made again"), "main has not moved: {said}");
    }

    /// A repository whose main is at a first commit, `source` one, which main's directory for the tests is at, holding
    /// a build of main's (`MAINS`, long ago); and work 205's directory for
    /// the tests, at the work's commit on a branch of its own, `source` two, holding a build of the work's own (`the
    /// work's` in a record of cargo's, a profile's). Returns the work's commit. Every directory is given back.
    fn main_and_a_checked_work(machine: &Machine) -> String {
        let first = machine.commit(&[("source", "one")]);
        machine.run("main", &["take", "main", "test", &first]);
        let main = machine.builds().join("main/test");
        for file in MAINS {
            machine.put(&main, file, "main's", SystemTime::now() - Duration::from_secs(1000));
        }
        machine.run("main", &["release", "test"]);
        machine.git(&machine.repository(), &["checkout", "-q", "-b", "work"]);
        let checked = machine.commit(&[("source", "two")]);
        machine.git(&machine.repository(), &["checkout", "-q", "-"]);
        machine.run("check", &["take", "205", "test", &checked]);
        let work = machine.taken("check");
        machine.put(&work, WORKS, "the work's", SystemTime::now());
        machine.run("check", &["release", "test"]);
        checked
    }

    /// Whether a path is a directory with nothing in it.
    fn empty_dir(path: &Path) -> bool {
        std::fs::read_dir(path).is_ok_and(|mut entries| entries.next().is_none())
    }

    /// Files of main's build: a library; the page's packages and npm's `.bin`; and a record of cargo's.
    const MAINS: [&str; 4] = [
        "target/ci/deps/libdependency-1.rlib",
        "client/node_modules/package/index.js",
        "client/node_modules/.bin/tool",
        "target/ci/.fingerprint/dependency-1/invoked.timestamp",
    ];

    /// A record of cargo's in the work's build, which main's lacks.
    const WORKS: &str = "target/ci/.fingerprint/all-2/invoked.timestamp";

    // After a merge, main's directory becomes the merged work's, which its check built at the tree the merge landed:
    // the two are exchanged, and main's old directory stands where the work's stood, until the work's directories are
    // removed as merged. Nothing is written: each file of both keeps its inode, its content and its time. What main's job
    // does not make is removed from it and said, so that a new work, copied from it, does not take it: what tests keep in
    // `target/tmp`, nextest's records, those of the fast checks, and Vitest's cache in `node_modules`. `target/tmp`
    // itself stays, and is made where it is missing: cargo makes it only when it compiles a test program, and the tests
    // that put files in it (`CARGO_TARGET_TMPDIR`) find it there in every copy of main's. A run that finds main at the
    // tree already, as the daily one and a run sent again, says so and takes nothing, and still removes what main's job
    // does not make, as a job stopped after the exchange leaves it; an empty directory is left.
    #[test]
    fn a_merged_works_directory_becomes_mains_without_a_file_written() {
        let machine = Machine::new();
        let checked = main_and_a_checked_work(&machine);
        let (main, work) = (machine.builds().join("main/test"), machine.builds().join("205/test"));
        // What the work's tests and requests kept, each in the directory to be removed.
        let kept = [
            ("target/tmp", "real-repository-1/repository"),
            ("target/nextest", "ci/junit.xml"),
            ("target/fast-lint", "clippy/all.json"),
            ("target/fast-rust-tests", "cargo"),
            ("client/node_modules/.vite", "vitest/results.json"),
        ];
        for (dir, file) in kept {
            machine.put(&work, &format!("{dir}/{file}"), "the work's", SystemTime::now());
        }
        let seen = |dir: &Path, file: &str| {
            let meta = dir.join(file).metadata().unwrap_or_else(|e| panic!("{file}: {e}"));
            (meta.ino(), meta.modified().unwrap(), read(&dir.join(file)))
        };
        let mains: Vec<_> = MAINS.iter().map(|f| seen(&main, f)).collect();
        let works = seen(&work, WORKS);
        let merge = machine.commit_saying(&[("source", "two")], "Do a thing\n\nItem: 10\nWork: W205");
        let said = machine.run("main", &["take", "main", "test", &merge]);
        // The line that says what was removed: the machine stands in `target/tmp`, which the other lines name too.
        let removed = |said: &str| {
            let line = said.lines().find(|l| l.starts_with("Removed from main's directory"));
            line.unwrap_or("").to_string()
        };
        let tree = machine.git(&machine.repository(), &["rev-parse", &format!("{checked}^{{tree}}")]);
        assert!(
            said.contains(&format!("Took W205's directory, which its check built at {tree}")),
            "{said}"
        );
        assert_eq!(machine.taken("main"), main);
        assert_eq!(read(&main.join(".git/HEAD")).trim(), merge);
        assert_eq!(seen(&main, WORKS), works, "the work's build was written");
        for (dir, _) in kept {
            if dir == "target/tmp" {
                assert!(
                    empty_dir(&main.join(dir)),
                    "main's {dir} is not an empty directory: {said}"
                );
            } else {
                assert!(!main.join(dir).exists(), "main keeps {dir}");
            }
            assert!(removed(&said).contains(dir), "{dir} is not said removed: {said}");
        }
        assert!(
            said.contains("Removed from main's directory what main's job does not make: "),
            "{said}"
        );
        for (file, before) in MAINS.iter().zip(&mains) {
            assert_eq!(&seen(&work, file), before, "main's old {file} was written");
        }
        assert_eq!(
            read(&work.join("source")),
            "one",
            "main's old checkout is not where the work's was"
        );
        machine.run("main", &["release", "test"]);

        // A new work starts from it, the work's build and the packages, without what was removed.
        let said = machine.run("new", &["take", "206", "test", &merge]);
        assert!(said.contains("Made from"), "{said}");
        let new = machine.taken("new");
        assert_eq!(read(&new.join(WORKS)), "the work's");
        assert_eq!(read(&new.join(MAINS[1])), "main's");
        for (dir, _) in kept {
            if dir == "target/tmp" {
                assert!(
                    empty_dir(&new.join(dir)),
                    "the new work's {dir} is not an empty directory"
                );
            } else {
                assert!(!new.join(dir).exists(), "the new work has {dir}");
            }
        }
        machine.run("new", &["release", "test"]);

        // Main at the tree already; what a job stopped after the exchange left, from before main's build ended.
        let long_ago = SystemTime::now() - Duration::from_secs(1000);
        machine.put(&main, "target/stray/left", "", long_ago);
        machine.put(&main, "client/node_modules/.cache/left", "", long_ago);
        std::fs::remove_dir_all(main.join("target/tmp")).unwrap();
        let said = machine.run("main", &["take", "main", "test", &merge]);
        assert!(
            said.contains(&format!("Main's directory is at {tree} already")),
            "{said}"
        );
        assert!(!said.contains("Took W") && !said.contains("Builds again"), "{said}");
        assert!(
            !main.join("target/stray").exists() && !main.join("client/node_modules/.cache").exists(),
            "{said}"
        );
        assert!(
            empty_dir(&main.join("target/tmp")) && !removed(&said).contains("target/tmp"),
            "{said}"
        );
        assert_eq!(read(&main.join(WORKS)), "the work's");
        machine.run("main", &["release", "test"]);

        // Main's old directory goes with the merged work's.
        let said = machine.run("upkeep", &["clean"]);
        assert!(!machine.builds().join("205").exists(), "{said}");
        assert!(machine.builds().join("206/test").is_dir() && main.is_dir(), "{said}");
    }

    // Main builds again, in its own directory, where no work's is to be taken, each time saying why: the merge names no
    // work, as a push made outside the engine; the work's directory is not there, as one removed or a work that changed
    // only the design tree; it is at another tree than the merge, as one that took a later commit; a job holds it; or
    // the machine refuses the exchange, which is warned of. The work's directory is left as it was.
    #[test]
    fn main_builds_again_where_no_merged_works_directory_can_be_taken_and_says_why() {
        let machine = Machine::new();
        main_and_a_checked_work(&machine);
        let main = machine.builds().join("main/test");
        let work = machine.builds().join("205/test");
        // Main's at a commit of `source` with a message, which says why it builds again, `{merge}` standing for the
        // commit.
        let builds_again = |source: &str, message: &str, why: &str| {
            let merge = machine.commit_saying(&[("source", source)], message);
            let said = machine.run("main", &["take", "main", "test", &merge]);
            let why = why.replace("{merge}", &merge);
            assert!(said.contains(&why) && !said.contains("Took W"), "not {why:?}: {said}");
            assert_eq!(read(&main.join(".git/HEAD")).trim(), merge);
            assert!(!main.join(WORKS).exists(), "main took the work's build: {said}");
            assert_eq!(read(&work.join(WORKS)), "the work's");
            machine.run("main", &["release", "test"]);
        };
        let none = "A change";
        let w205 = "Do a thing\n\nItem: 10\nWork: W205";
        let w207 = "Do a thing\n\nWork: W207";
        // The work's tree, but no work named.
        builds_again("two", none, "Builds again: {merge} names no work");
        builds_again("three", w207, "Builds again: W207's directory is not there");
        builds_again("four", w205, "Builds again: W205's directory is at another tree");
        let checked = machine.git(&machine.repository(), &["rev-parse", "work"]);
        machine.run("holder", &["take", "205", "test", &checked]);
        builds_again("two", w205, "Builds again: a job holds W205's directory");
        machine.run("holder", &["release", "test"]);
        // Away from the work's tree, so that the next is not at it already.
        builds_again("five", none, "Builds again: {merge} names no work");
        let python = machine.dir.path().join("bin/python3");
        write(&python, "#!/bin/bash\necho 'Invalid argument' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&python, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let refused = format!(
            "::warning::Builds again: the exchange of {} and {} failed: Invalid argument",
            main.display(),
            work.display()
        );
        builds_again("two", w205, &refused);
    }

    // Reference: the script's header and `lock_of`: the jobs of the two roles, `test` and `lint`, go on at once, each in a
    // directory with a lock of its own. So after a merge main's lint directory becomes the work's lint directory, not the
    // work's tests' one, even while a job holds the work's tests' directory; that job stops only main's tests' directory
    // from taking it. Clippy builds in cargo's profile `debug`, which holds `.fingerprint` like every profile, so main
    // keeps it.
    #[test]
    fn each_role_of_main_takes_the_merged_works_directory_of_its_own_role() {
        let machine = Machine::new();
        let first = machine.commit(&[("source", "one")]);
        machine.git(&machine.repository(), &["checkout", "-q", "-b", "work"]);
        let checked = machine.commit(&[("source", "two")]);
        machine.git(&machine.repository(), &["checkout", "-q", "-"]);
        let mark = "target/debug/.fingerprint/all-2/invoked.timestamp";
        for role in ["test", "lint"] {
            machine.run("main", &["take", "main", role, &first]);
            machine.run("main", &["release", role]);
            machine.run("check", &["take", "205", role, &checked]);
            let work = machine.builds().join("205").join(role);
            machine.put(&work, mark, &format!("the work's {role}"), SystemTime::now());
            machine.run("check", &["release", role]);
        }
        machine.run("holder", &["take", "205", "test", &checked]);
        let merge = machine.commit_saying(&[("source", "two")], "Do a thing\n\nItem: 10\nWork: W205");
        let main = machine.builds().join("main");

        let said = machine.run("main", &["take", "main", "lint", &merge]);
        assert!(said.contains("Took W205's directory"), "{said}");
        assert_eq!(read(&main.join("lint").join(mark)), "the work's lint", "{said}");
        machine.run("main", &["release", "lint"]);

        let said = machine.run("main", &["take", "main", "test", &merge]);
        assert!(said.contains("Builds again: a job holds W205's directory"), "{said}");
        assert!(!main.join("test").join(mark).exists(), "{said}");
        machine.run("main", &["release", "test"]);
        machine.run("holder", &["release", "test"]);
    }

    // Each step of a job runs in the box where the directory taken stands at one path, $HOME/work-builds/box, the same
    // for every directory, starting in the same place under it as the step starts under the directory (a step that starts
    // elsewhere starts where it is), with bash's settings for a step of GitHub's. Where no directory was taken, as in a
    // step that runs after `take` failed, the step runs where it stands, outside any box. A step's code of exit is the
    // job's to see.
    #[test]
    fn a_step_runs_in_the_box_where_the_directory_taken_stands_at_one_path() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        machine.run("tests", &["take", "205", "test", &commit]);
        let work = machine.taken("tests");
        create_dir_all(work.join("client")).unwrap();
        let step = machine.job("tests").join("step.sh");
        write(&step, "pwd\nfalse\necho after\n").unwrap();
        let the_box = machine.dir.path().join("home/work-builds/box");
        assert!(the_box.is_dir(), "the path the box binds at is not there to bind at");
        let run = |checkout: Option<&Path>, at: &Path| {
            let mut box_ = machine.script("tests", &["box", step.to_str().unwrap()]);
            box_.current_dir(at).env_remove("CHECKOUT");
            if let Some(checkout) = checkout {
                box_.env("CHECKOUT", checkout);
            }
            let done = box_.output().expect("bash starts");
            (
                done.status.code(),
                String::from_utf8_lossy(&done.stdout).trim().to_string(),
            )
        };
        let before = machine.boxes().lines().count();
        let (code, said) = run(Some(&work), &work.join("client"));
        assert_eq!((code, said.as_str()), (Some(1), work.join("client").to_str().unwrap()));
        let call = machine.boxes().lines().nth(before).expect("a box").to_string();
        let want = format!(
            "--dev-bind / / --bind {} {} --chdir {}/client -- bash --noprofile --norc -eo pipefail {}",
            work.display(),
            the_box.display(),
            the_box.display(),
            step.display()
        );
        assert_eq!(call, want);
        let elsewhere = machine.job("tests");
        let (_, said) = run(Some(&work), &elsewhere);
        assert_eq!(said, elsewhere.to_str().unwrap());
        assert!(machine.boxes().ends_with(&format!(
            "--chdir {} -- bash --noprofile --norc -eo pipefail {}\n",
            elsewhere.display(),
            step.display()
        )));
        let calls = machine.boxes().lines().count();
        let (code, said) = run(None, &elsewhere);
        assert_eq!((code, said.as_str()), (Some(1), elsewhere.to_str().unwrap()));
        assert_eq!(
            machine.boxes().lines().count(),
            calls,
            "a box was made with no directory taken"
        );
    }

    // A machine on which bubblewrap cannot make a box takes no directory: the step says so as an error, with what
    // bubblewrap said, before it holds or makes anything.
    #[test]
    fn a_machine_that_cannot_make_the_box_takes_no_directory_and_says_why() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        let done = (machine.script("tests", &["take", "205", "test", &commit]))
            .env("BWRAP_REFUSES", "No permissions to create a new namespace")
            .output()
            .expect("bash starts");
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(!done.status.success(), "{said}");
        assert!(
            said.contains("::error::bubblewrap cannot make the box")
                && said.contains("bwrap: No permissions to create a new namespace"),
            "{said}"
        );
        assert_eq!(std::fs::read_dir(machine.builds()).unwrap().count(), 0);
        assert!(!machine.job("tests").join("work-build-test").exists(), "a lock is held");
    }

    // A later commit changes only the files that differ: one that does not keeps its time, by which cargo takes it for
    // unchanged, though its time is not what git recorded, and what the last job left goes, but for what it built.
    #[test]
    fn a_checkout_moved_to_a_commit_writes_only_what_differs_and_keeps_what_was_built() {
        let machine = Machine::new();
        machine.commit(&[("kept", "one"), ("changed", "one"), (".gitignore", "target/\n")]);
        let work = machine.checkout("205");
        let before = SystemTime::now() - Duration::from_secs(1000);
        let kept = File::options().write(true).open(work.join("kept")).unwrap();
        kept.set_modified(before).unwrap();
        create_dir_all(work.join("target")).unwrap();
        write(work.join("target/built"), "a test").unwrap();
        write(work.join("left"), "by the last job").unwrap();

        let commit = machine.commit(&[("changed", "two")]);
        machine.run("tests", &["take", "205", "test", &commit]);
        assert_eq!(read(&work.join("changed")), "two");
        let time = work.join("kept").metadata().unwrap().modified().unwrap();
        assert_eq!(time, before, "a file that does not differ is not written");
        assert_eq!(read(&work.join("target/built")), "a test");
        assert!(!work.join("left").exists());
    }

    // Two jobs that take one directory take turns: the second waits until the first gives it back, and has it then. The
    // directory of the other role is not held.
    #[test]
    fn two_jobs_that_take_one_directory_take_turns() {
        let machine = Machine::new();
        let commit = machine.commit(&[("source", "one")]);
        machine.checkout("205");
        machine.run("first", &["take", "205", "test", &commit]);
        assert!(!machine.free("205.test") && machine.free("205.lint"));
        let mut second = (machine.script("second", &["take", "205", "test", &commit]).spawn()).expect("bash starts");
        until("the second job waits for the lock", || machine.waited_for("205.test"));
        assert!(!machine.job("second").join("env").exists(), "it went on");
        machine.run("first", &["release", "test"]);
        assert!(second.wait().expect("the second job's step ends").success());
        assert_eq!(machine.taken("second"), machine.builds().join("205/test"));
        assert!(!machine.free("205.test"), "the second job holds it");
        machine.run("second", &["release", "test"]);
        until("the lock is given back", || machine.free("205.test"));
    }

    // A directory's name is one name, and a commit its 40 digits: what else is given takes nothing, and the step that
    // gives the directory back, which runs in any case, has nothing to give back.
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
    // for a day; never main's, nor one a job holds.
    #[test]
    fn the_directories_of_merged_works_and_those_no_job_takes_are_removed() {
        let machine = Machine::new();
        let main = machine.builds().join("main/test");
        create_dir_all(&main).unwrap();
        machine.git(&main, &["init", "-q"]);
        let merge = "Do a thing\n\nItem: 10\nWork: W104";
        machine.git(&main, &["commit", "-q", "--allow-empty", "-m", merge]);
        let now = SystemTime::now();
        let long_ago = now - Duration::from_secs(25 * 60 * 60);
        for (name, at) in [
            ("main", long_ago),
            ("10", now),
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
        assert_eq!(left, ["10", "102", "14900k-2", "main"], "{said}");
        let builds = machine.builds().display().to_string();
        assert!(
            said.contains(&format!("Removed {builds}/104: its work has merged")),
            "{said}"
        );
        assert!(
            said.contains(&format!(
                "Left {builds}/102, which a job holds: no job has taken it for a day"
            )),
            "{said}"
        );
    }
}
