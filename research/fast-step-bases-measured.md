# What it costs to work out the commit of main a fast run stood on, and what judging the steps costs

Whom it serves: decision `the-seconds-of-each-step-of-a-fast-run-are-judged-by-the-history-of-the-same-step-and-unit`,
whose rejected line about working out the bases at each judgment rests on it, and whoever next changes where the commit a
run stood on is kept. It is kept until that decision changes.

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

## What is not known

- Whether the groups of runs on one commit of main hold enough runs for their median to be steady, and whether two groups
  past the line are too few or too many for a step to be called slower. Both are to be judged on the records of the first
  weeks; the first version only reports.
- What the upload of the lint job's seconds costs the job: no tool an agent has reads the start and the end of a step of
  a run, so it was not measured. The lint job's own time is in `timed_jobs` (6,075 fast jobs; the lint job a mean of 68 s
  in 1,198 runs, 6 to 297 s).
