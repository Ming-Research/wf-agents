# Does the fast workflow wait less when only Rust tests are named, once it starts no browser for them?

Item #604. Whom it serves: whoever judges the change of `.github/workflows/fast.yml` that made the step `Find the page
tests named` leave out the browser's tests for a name a Rust test ran, and whoever changes that step again. It is kept
until that step changes again, and then replaced by the numbers of that change.

## 1. Written before the measuring

**Question.** For a `run_tests` that names only one Rust test, does the change make the step `Find the page tests
named` and the whole job `test` of `fast.yml` take less time?

**Proposal.** A name that a Rust test ran, which the Rust step's JUnit shows, is not looked for among the browser's
tests, so Chromium is not installed and the browser project's tests are not listed.

**Comparison.** Pairs of runs of `fast.yml` on the same commit, on the same kind of runner (`14900k`), naming the same
single existing Rust test: one run with `fast.yml` as main holds it (before), one with the work branch's copy (after).
Each pair is asked for in the order after, before, then before, after, then after, before, so that no side always goes
first. Three pairs, all asked at once, so that the runs of one pair meet the same load of the machine.

**Measure.** For each run: the time of the step `Find the page tests named` as the log's own time stamps give it (the
step's first and last log line, finer than a second), and the total time of the job `test` as GitHub gives it. A log
line that shows `playwright install` or `vitest list --project browser` in a run counts the browser as started.

**What rejects the proposal.** Any of: a run after the change that starts the browser; the median of the step after the
change not lower than the median before it by at least a second; the median of the job `test` after the change not
lower than before. Another work's runs on the same machine add noise to both sides; a pair whose two runs did not run
at the same time is read as such and said.

This is a test of a prediction: the criterion above was written before any run of the branch's copy was asked for. The
numbers of earlier runs of main's copy (section 2) were seen before it was written, and are a first look, not a result.

## 2. A first look, before the criterion

Run 46297849049 (main's `fast.yml`, the commit `2f441b91b`, nine Rust tests named): the step `Find the page tests
named` ran from 18:56:12 to 18:56:19, 7 s (GitHub's step stamps, whole seconds); its log shows the Chromium install and
both lists. The item reported 8.0 to 10.3 s for this part of run 45002604590 and 2.7 s for the list of the unit
project alone.

## 3. The runs

Taken on 2026-11-29. The commit 1a05b9f0d, the test `every_script_of_the_workflows_parses`; "after" is the branch's copy
of `fast.yml`, "before" is main's. All six were asked within 9 s of each other, in the order after-1, before-1,
before-2, after-2, after-3, before-3 (pairs 1, 2 and 3 are the first and second, third and fourth, fifth and sixth),
while other works' runs were on the same machine. The step's time is GitHub's start and end stamps of the step (whole
seconds); a "before" run prints nothing after the step's commands, so no finer stamp exists for it. For an "after" run
the stamp of its line `Taken as a Rust test's` is when the unit project's list ended.

| Run | Side | Step `Find the page tests named` | Job `test` | Unit list ended at |
|---|---|---|---|---|
| 46298175008 | after, pair 1 | 18:58:45 to 18:58:47, 2 s | 45 s | 2.0 s into the step |
| 46298177508 | before, pair 1 | 18:58:49 to 18:58:54, 5 s | 50 s | |
| 46298180238 | before, pair 2 | 18:59:29 to 18:59:34, 5 s | 23 s | |
| 46298183645 | after, pair 2 | 18:58:18 to 18:58:20, 2 s | 12 s | 2.2 s into the step |
| 46298186872 | after, pair 3 | 18:58:32 to 18:58:35, 3 s | 26 s | 3.0 s into the step |
| 46298189272 | before, pair 3 | 18:58:31 to 18:58:38, 7 s | 26 s | |

(commands: `gh run view <id> --json jobs`, and `gh run view <id> --log` for the stamps of the lines.)

Against the criterion of section 1:

- No run after the change started the browser: the step took 2 to 3 s, the time of the unit list, against 5 to 7 s with
  the browser; the log of each prints `Taken as a Rust test's, not looked for among the browser's tests:` for the test
  named. The commands are in the log as the script's text only, so this is read from the times and that line, and the
  stubbed calls of the test in `crates/carry/tests/workflows.rs` show the install and the browser's list not made.
- The step: median 2 s after, 5 s before, lower by 3 s (the criterion asked for at least 1 s). Met. The times of the
  three runs before (5, 5, 7 s) agree with run 46297849049 (7 s) and run 46298200083 (5 s) of main's copy, asked
  separately.
- The job `test`: the medians are 26 s after (45, 12, 26) and 26 s before (50, 23, 26), so the median after is not
  lower than before and the criterion of section 1, as written, is not met. This is the result against that clause; no
  condition was written afterwards to take its place, and this work claims no measured saving of the job's time. The job's
  time is mostly the steps before this one (in run 46298175008 the step starts 39 s after the job does, in run
  46298183645 6 s after), which differ from run to run with what the machine had built and with the other runs on it,
  so the medians of three runs compare different builds. As an exploratory observation only, the job after minus the
  job before in each pair is -5 s, -11 s and 0 s. The runs of pair 1 and pair 3 started their step 4 s and 1 s apart;
  those of pair 2 did not run at the same time (the step started at 18:58:18 after and 18:59:29 before, 71 s apart, the
  run before having waited for a runner), so the -11 s of pair 2 is not a comparison under one load and is not read as
  one. The step's 2 s against 5 s of that pair is kept in the table, and counted in the median of the step with the
  others.

A run of the branch's copy that names a browser test beside a Rust test (run 46298448719: `every_script_of_the_workflows_parses`
and `a segmented switch > looks pressable on hover only in the choices not taken`) took 6 s in the step, installed and
listed the browser, ran the file `src/switch.browser.test.tsx` in Chromium and reported the browser test in
`page.xml` and the Rust test in `rust.xml`; its log says `Taken as a Rust test's` for the Rust test only. The names
that nextest wrote in `rust.xml` in that run are read as `<testcase name="every_script_of_the_workflows_parses"
classname="carry::workflows" ...>`, which is what the step reads.
