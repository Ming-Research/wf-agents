# What it costs to work out the commit of main a fast run stood on, what judging the steps costs, and what one more job costs a request

Whom it serves: decision `the-seconds-of-each-step-of-a-fast-run-are-judged-by-the-history-of-the-same-step-and-unit`,
whose first line says the engine keeps the commit of main a run stood on; decision
`every-project-meets-one-contract-for-its-tests`, whose `rejected` line about a job that merges the artifacts rests on
the section on what one more job costs; and whoever next changes where that commit is kept, how the steps are judged or
how the lint's seconds reach the engine. It is kept until those decisions change.

Each claim says how it is known: (read) from the engine's own records by `query`, on 2026-12-03; (measured) by hand on
this repository, on 2026-12-03.

## The question and what would reject the proposal

Question: may the commit of main a fast run stood on, when it was made and the work its message names be worked out each
time the runs are judged, from the run's commit that the engine keeps, instead of being kept with the run?

The comparison, written before it was made: the time git takes to give those three for every fast run kept, against one
hundredth of the median wall time of a fast job. Worked out each time is the proposal; if its total is under that
hundredth, the columns that keep the commit are not added, and if it is at or above it they are. Principle
`state-from-records` lets a value that can be worked out from the records be kept when it is measured too slow to work out.

## What was found

| What | Value | How known |
|---|---|---|
| Runs of the fast workflow kept | 3,874, on 3,382 commits | read, `timed` with workflow `fast.yml` |
| Jobs of those runs that have a time | 6,075 | read, `timed_jobs` |
| The median of their times | 50 s | read |
| One hundredth of it, the standard | 0.5 s | worked out |
| `git merge-base` of a commit with main, then `git show -s --format=%ct%n%B` of the result, for ten commits | a median of 24.7 ms for the two together (23.1 to 26.7 ms), 246 ms for the ten | measured, as the engine runs them: two processes of git in the repository |
| All the runs kept, each worked out | 3,874 x 24.7 ms = 95.7 s (83.5 s for the 3,382 commits alone) | worked out |

The total is over the standard by a factor of about 190, so the commit, its time and its work are kept with each run
(`timed.base_commit`, `timed.base_time`, `timed.base_work`), worked out once, as the run is kept.

## What judging the steps of the runs costs

The engine judges the steps of a project's runs each time it keeps a fast run that has steps, in the loop that takes
everything the engine is told. The runs are 3,805 each with 30 steps (a stand-in for the 3,874 kept, with the 3,382
commits), judged in a test of the driver on the CI's runners, three readings of each way, on 2026-12-03 (measured; the test
was taken out after it, and the commits of the work that hold it are in the history of the branch):

| What is judged | Readings (ms) |
|---|---|
| All the runs, each step grouped by its commit of main, strings as keys, a sorted list for each line | 125, 132, 184 |
| The same, with the keys borrowed and the lines drawn from a tree of counts | 110, 111, 119 |
| The same, over the newest 200 commits of main of the project (`STEP_HISTORY`) | 7.2, 7.2, 7.8 |
| The steps of the run kept only, over the newest 200 | 9.4, 9.4, 9.4 |

The cost of the first two grows with every run kept, as the number of runs does; the third does not. A judgment over the
latest 200 commits costs 0.02% of the median fast job of 50 s, and the stall of the loop it causes is under 10 ms, where
the whole of the history would have stalled it for 0.11 s now and 1.1 s with ten times the runs.

What is not measured: whether 200 commits of main are enough for a step that few runs take (a crate that is compiled
once in ten runs has about 20 groups of values in them, which is what a line needs); that is judged on the records of the
first weeks, as is the number of groups that say a step is slower.

## What one more job costs a request that lints

The lint's seconds reach the engine by an upload step in the lint job. The other way considered is a job that merges the
artifacts of the jobs into one, as the full workflow does. It does not replace the upload: each job would still upload its
own artifact, and one job more would merge them. The upload step's cost is in both, so the choice rests on what one more
job costs a request. It would have been rejected if one more job started in under a second at the median. What the engine's
records give, from `timed_jobs` (read, on 2026-12-03; the jobs of fast workflows that have both a start and a wait):

| What | Value |
|---|---|
| Time a job waited for a runner, from when the host created it to when it started: every project, 2,961 jobs | median 2 s, least 1 s, ninetieth percentile 236 s |
| The same for this project's `lint` (827 jobs) and `test` (1,819 jobs) | median 2 s and 2 s; ninetieth percentile 248 s and 277 s |
| A job named `results` in the fast workflows of two other projects (85 and 61 jobs) | waited a median of 3 s, ran a median of 6 s and of 7 s |
| This project's `lint` job, from start to end | median 58 s |

So one more job costs a request about 2 s to start at the median, and minutes one time in ten, besides its own run. What the
`results` jobs of the other projects do I have not read, as their workflows are not in this repository: the row is what a
job of that name took, and it is no measure of a merge as such.

## What is not known

- Whether the groups of runs on one commit of main hold enough runs for their median to be steady, and whether two groups
  past the line are too few or too many for a step to be called slower. Both are to be judged on the records of the first
  weeks; the first version only reports.
- What the upload of the lint job's seconds costs the job. A request of `run_tests` cannot time it: the engine asks for the
  fast workflow as main holds it, never a work's copy (the head of `.github/workflows/fast.yml`), so a commit of the work
  that repeats the step to time the repeats runs without them. A request on a commit whose lint step began with `exit 1`
  passed the lint in 8 s (run 47074099629), which shows it. No tool an agent has reads the start and the end of a step
  either. It can first be read after this work merges, as the change of the lint job's median (58 s above; a mean of 68 s
  in 1,198 runs, 6 to 297 s, in the first read) in `timed_jobs`.
