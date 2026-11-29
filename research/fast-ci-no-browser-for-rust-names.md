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
