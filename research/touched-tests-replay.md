# Which old tests a change touches: the checks before a merge replayed

For: the owner, who chooses how widely the tests a change touches are taken (item #596), and the reviews of the work
that builds the run of those tests. Kept: while the run of the tests a change touches is built as #596 builds it;
deleted when the way the project chooses those tests changes again, git keeping it.
Written: 2026-11-30, from the engine's records and this repository's git as they stood that day.

Files: this report; `touched-tests-replay/queries.sql`, the queries on the engine's records (Q1 to Q8), with the
results of those that are a few rows; `touched-tests-replay/failed-in-full-checks.json`, the result of Q1;
`touched-tests-replay/unit-times.csv`, the result of Q3; `touched-tests-replay/replay.py`, which replays both against git
(its docstring says how to run it); and what it wrote: `failed-classified.csv`, `failed-summary.md`, `cost.csv`,
`cost-summary.md`. Each claim says how it is known: (measured) on that data, (read) from the source, (inferred).

## 1. The question

A work changed an old test and did not run it; the full CI ran it first at the check before the merge, which went red
and sent the work back through the implementation and the three reviews (observation 1423, work 553). The engine is to
run, before the reviews, the old tests the change touches, worked out from the files it changed. How widely should
"touches" be taken: which red checks would each way have caught, and what would each way run?

Decided before measuring: a way is worth its cost where it catches most of the red checks the work itself caused at a
small share of the suite's time; a way that runs most of the suite on a typical change is no better than the full
workflows, which run once before the merge by the owner's decision (decision
the-check-before-the-merge-is-the-full-workflows-once). No result was set in advance as the one that rejects a way:
this is a comparison of the ways on the same data, and its result is the table in section 3.

## 2. How it was measured

- The red checks: every test that failed in a check before a merge of a wf-agents work, 200 failures in 55 checks of 42
  works, from work 28 on (Q1; the records hold test results from work 28 on). In all, wf-agents' works ran 122 such
  checks in 80 works (Q2). (measured)
- Flaky tests are left out: those commit b438e3355 (#593) made wait for what they need, that is carry's
  `host::github::tests::*`, `carry::gate` and the console's browser tests. 18 of the 55 checks failed on them alone;
  37 checks, in 32 works, failed on at least one other test. (measured, by that commit's list)
- For each failure, `replay.py` works out the work's own change at the commit checked (from where it left main to the
  commit, by git) and says how near the change came to the test: it edits the file that defines it (`file`); the Rust
  module of the test or one above it, or for a page test a file its imports reach (`module`); a source of the test's own
  unit, its test binary or for a library the crate's `src/` (`unit`); a file of its crate, or for a page test any file
  of `client/` (`package`); a crate its crate depends on at any depth, or the workspace's `Cargo.toml` or `Cargo.lock`
  (`deps`). A check is caught by a way only where every failure in it that is not flaky is caught. (measured)
- `+reads` adds the files outside `crates/` that a crate's sources name as `../../<path>` (the flow's files,
  `wf-agents.toml`, `client/`, `db/`, `.config/`, `.github/`, `docs/`): a crate is touched where the change edits one
  of those its sources name. The table `READS` in `replay.py` was written from `git grep` at 373ed30c8; a run could work
  it out the same way each time. Either way it finds only reads written as `../../<path>`: a path built another way, and
  what a crate reads at the repository's root, are not in it. (measured, by `git grep`)
- What each way runs: for each of the 80 merges on main before 373ed30c8, the tests each way selects, and their time
  as the sum of each test's mean time in the merged checks of works 590 and later (Q3). The time is serial: one test
  after another. For `file` and `module` a Rust unit's tests are taken as alike in time. (measured; the alike tests are
  an approximation)

## 3. The results

| Way | Red checks caught whole (of 37) | Works (of 32) | Merges that run no test (of 80) | Tests, median | Serial s, median | Serial s, mean | Serial s, 90th percentile | Merges over 600 s |
|---|---|---|---|---|---|---|---|---|
| file | 8 | 7 | 9 | 134 | 19.8 | 61.7 | 170.6 | 0 |
| module | 14 | 13 | 5 | 676 | 192.2 | 188.5 | 515.9 | 2 |
| unit | 23 | 21 | 5 | 1049 | 199.3 | 270.9 | 676.0 | 8 |
| package | 30 | 26 | 5 | 1229 | 280.9 | 392.8 | 872.4 | 16 |
| deps | 36 | 31 | 5 | 2466 | 586.9 | 546.9 | 969.3 | 39 |
| unit +reads | 32 | 28 | 2 | 1556 | 262.8 | 430.8 | 773.0 | 29 |
| package +reads | 34 | 29 | 2 | 2031 | 399.0 | 508.6 | 946.2 | 32 |
| deps +reads | 36 | 31 | 2 | 3119 | 732.0 | 600.0 | 969.3 | 45 |

The whole suite is about 985 s serial (the largest merge's `deps`). (measured)

- Work 553, the case of observation 1423, is caught by every way: the test it changed is in the file it changed. Of the
  37 checks, 13 had a failure at `file`, and 8 had nothing wider. (measured)
- The 7 checks `package` misses each failed on a test of a crate the change did not edit: tests that read the flow's
  files (works 104, 363, 576, 609), or the project's declaration (works 567, 618), and one new test (work 562). `deps`
  catches all but the new one; `+reads` catches 4 of them. (measured)
- Before those checks, a fast run of the same work had run the failed test in 10 of the 200 failures. (measured, Q1)

## 4. What it costs and what it saves

- A merged work of 560 and later had 4.6 versions of its head on average, the median 5 (Q4): a run before the reviews
  on each head is about five runs a work. (measured)
- The fast workflow's test job takes 50 s at the median and 108 s at the 90th percentile today (Q5), for runs of a few
  named tests and the build. The full workflow runs a third of the Rust tests, about 270 s serial, in a job of 94 to
  113 s on average (Q6), so `package`'s median of 281 s serial would take about two minutes a run. (inferred from
  those jobs, not run)
- A red check the work caused cost, in work 553, three runs of the implementation, the three reviews again and a second
  check (Q8). A round costs $0.48 for the implementation and $0.17, $0.22 and $0.10 for the three reviews (Q7), so about
  $1 a red check, besides a second run of the full workflows and the project's turn, which the check holds. (measured)
- With `package`, about 30 red checks in 80 works are caught before the reviews: some 0.4 a work, against some five runs
  of about two minutes each. In the work's time this is about even; it saves the rounds, the full workflows' second run
  and the project's turn. (inferred from the numbers above)

## 5. What it does not show

- The replay judges each way by the tests that failed at the check, not by a run: a way that selects a test would have
  run it, but whether a test fails in the fast workflow as it did in the full one is not tested here.
- The times are the merged checks' and serial; a run's wall time depends on how many tests run at once, which only a
  run of the touched tests after the change merges will show.
- Projects other than wf-agents are not replayed: their repositories are not here.
