# What each debug check of the branch costs the tests, and what making three of them cheaper saved

For: whoever judges the branch's test times (arch-test-times, part 4) and the owner's question on the check of the
kept index's catch-ups, and the reviewers of this work.
Kept: while the debug-only checks of `decide` and `work` stand as measured here; deleted when they change, git keeping
it.
Written: 2026-12-08. These are measurements of that day, on the full workflow (`ci.yml`) on the 14900K runner, which
builds the tests in the CI profile, with debug assertions.

## The time of each check

A measurement commit (branch `tt3h-checks-time`, 4a24cdec5 on 276fae8ab, never merged) times each debug block alone,
inside the block, with what is nested in it kept apart, and prints the totals as each thread ends. Its full run,
48020886133, ran 5,501 Rust tests; one failed, the source check that refuses a default with no reason, on the probe's
own code. `time_by_check.py` sums the timing over every test (`time-by-check-48020886133.txt`).

| Check (file) | Calls | Seconds, with what is nested | Of it, its own |
|---|---|---|---|
| a catch-up of the kept index held to the index built anew (`decide/src/index/kept.rs`, `brought_up`) | 56,654 | 9.91 | 9.91 |
| what a run was told (`decide/src/walk.rs`, `told_and_count`) | 28,921 | 4.40 | 0.03 |
| the next place (`work/src/lib.rs`, `tick`) | 230,885 | 3.36 | 0.41 |
| the latest version (`decide/src/view.rs`, `latest_version`) | 18,182 | 1.39 | 0.01 |
| the walk with a finish supposed (`decide/src/walk.rs`, `stuck_blocks`) | 3,598 | 0.98 | 0.00 |
| the other eight together | 28,158 | 0.32 | 0.03 |

Every debug block but the catch-up's runs its reference inside `uncounted`, a phase nested in the check's, so a check's
own share is small. All the time in debug blocks, the sum of every phase's own time, is 20.43 s: `uncounted`'s whole
time, 19.94 s, and the checks' own time outside it, 0.49 s. The column with what is nested adds up to 20.36 s; a
catch-up check nested in another check's reference is counted in both, and the probe does not split it.

The tests' times summed are 368.7 s in that run. A full run's summed time moves by tens of seconds from run to run
(`sums.txt`: 352.8 s and 389.0 s for two commits a few changes apart), so a saving of a second shows only in counts
and in the probe's own times.

## What three cheaper checks read, before and after

The work made three of the five costliest checks cheaper, each still comparing the same two things: the version checks
of the view read the one block's versions as their reference; the check of what a run was told keeps its copy of the
records before each run's start with the kept index, made once while that index lives; and the check of the next place
reads the records' lists through the latest place the kept index read and the entries added since, and the work's own
lists whole. The other two, the catch-up's check and the walk with a finish supposed, are the owner's question.

Each change is judged by an exact count. Two counting commits, never merged, count what each check's reference reads,
inside `uncounted` so that the tests that count what a reading reads are not disturbed: `tt3j-before` (30a47b35b, on
276fae8ab), run 48026102560, and `tt3j-after` (9aa875b03, on the work's d996ce11e), run 48026210058. Each failed only
the source check, on the counting code. `sum_counts.py` sums them over every test (`counts.txt`):

| Check | What its reference reads | Before | After |
|---|---|---|---|
| the view's versions | versions | 72,777 | 27,577 (38 %) |
| what a run was told | copies of the records before a run's start, each indexed whole | 28,923 | 8,377 (29 %) |
| what a run was told | copies before a place given, each indexed whole | 1,199 | 1,199 |
| the next place | entries of the records' lists | 2,448,074 | 112,304 (5 %) |
| the next place | entries of the work's own lists | 440,728 | 440,197 |

In all, the next place's check reads 552,501 entries where it read 2,888,802 (19 %), and the check of what a run was
told makes 9,576 copies and whole builds where it made 30,122 (32 %).

As a bound only: the work's own full run, 48026001308, summed 386.1 s, inside the range runs move by. The decide test
that reads a work that went round twice at every place, which asks what each run was told at each place, took 0.674 s
there against 0.814 s and 0.797 s in two runs of the base.
