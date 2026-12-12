# Where the measurement rust-build keeps its build directories on the NUC

Written on 12 December 2026 for #991, before anything below "What was measured" ran. It is kept while the measure
workflow keeps its scratch where this record chose, and is read again by whoever moves it.

Each claim says how it is known: (read) from the engine's records or the repository, (measured) in the run named, or
(inferred), with how it would be confirmed.

## What is known

- Every run of main's `rust-build` on the NUC has failed before building anything, at the room check of the prepare
  phase (read: the results kept in W684's `test_runs`, versions 379 and 391, on 7 December, and W976's, versions 210
  and 234, runs 48913165221 and 48917247534, on 12 December). Each says: `the scratch directory
  /dev/shm/wf-agents-measure-.../rust-build/base has 15.6 GiB free, and the build directories of a side need 16`.
  W947's three passes there ran a script of its own branch instead (`research/cold-build-measured/cold_build.py` on
  W947's branch), which has no such check.
- The NUC's `/dev/shm` is a tmpfs of 15,990 MiB, empty when the job began. The machine has 8 processors, 31,979 MiB of
  memory (30,748 MiB available) and 8,191 MiB of swap. `/` is btrfs on a 953.9 GiB NVMe disk with 935,986 MiB free,
  and the runner's temporary directory (`$RUNNER_TEMP`) is on it (measured: run 48918500921, W991, a probe that printed
  them and failed). An empty `/dev/shm` of 15.6 GiB can never pass a check for 16.
- The 16 GiB came with the measurement on 2 December (671685a46): two pieces of 8 GB, the size of a work's directory
  of the tests after two changes on the 14900K (`research/build-per-work-measured.md`, "The machine", measured on 1
  December). That directory was built with debug information, which the profile `ci` dropped the next day
  (65609ea6a; the test programs fell from 2.7 GB to 0.7 GB, `docs/fast-checks.md`, item 6). The measurement ran on the
  14900K then, with 123 GB of memory; PR694 (b9974d50b, 5 December) moved it to the NUC and kept the 16.
- The sources grow fast. The bytes of the Rust files under `crates/` were 13,540,053 at d8e20be8a (4 December),
  18,253,259 at e7a5fcc25 (8 December) and 18,879,252 at bc98a263b (12 December) (read: `git ls-tree -r -l`). How much
  a build directory grows with them is not known (inferred: about in proportion).
- GitHub empties the runner's temporary directory at the beginning and end of each job (read: GitHub's documentation
  of the variable `RUNNER_TEMP`).

## The proposal and the questions, each written before its run

The proposal: the measure workflow keeps each measurement's scratch in the runner's temporary directory on the disk,
not in memory, and `rust-build` checks no fixed room. Memory has a ceiling of half the machine's memory that the
growing build will reach again, and only a fault tells when; the disk has 935,986 MiB free. Memory is kept only if
the disk makes the measurement worse.

1. With the build directories on the disk, does a first slice of `rust-build` (6 rounds, the pieces `whole` and
   `request`) end on the NUC within the job's 60 minutes, and how wide are the intervals of `total` of the twin and of
   the candidate against the base? The candidate's Rust files are the base's (no Rust file changed from 310b3bc59 to
   bc98a263b, read by `git diff --name-only`), so both comparisons are of no change.
2. Where question 1 rejects the disk: how much of `/dev/shm` does one slice take at its peak, and does the same slice
   with the build directories in memory give narrower intervals?

The run of question 1 is one request of `run_tests` naming `rust-build` with `file=crates/carry/src/lib.rs
tests=workflows::the_full_workflow_keeps_the_checks_a_merge_waits_for` (a test of the crate with the most members
under it, so that its request directory is among the largest), on a commit whose `measure/rust-build` sets
`MEASURE_SCRATCH` to `$RUNNER_TEMP/rust-build-scratch/<side>`. That commit is not kept.

The criterion. The disk is rejected if, after the first slice, the 95% interval of the twin's or the candidate's ratio
of `total` for a piece does not lie within the declared resolution (0.98 to 1.02), and the same slice with the build
directories in memory gives intervals that do. Where both miss it, the noise is the NUC's and not the disk's, and the
disk stays. Where the slice does not end within 60 minutes, the time each phase took is read from the run, and the
limits of the workflow and the declaration are a question of their own.

The run of question 2, made only where question 1 rejects the disk: a commit whose `measure/rust-build` runs the
prepare phase with no room check, samples the space used on `/dev/shm` every second, writes after each side and each
timed run the size of each piece's directory, and fails at the first run of round 2, printing what it wrote. It fails
in the step that times, so the prepare step passes and no second failure there joins the engine's fault (decision
`a-step-failing-for-several-works-on-a-machine-is-said-once-and-refused`). Then the same request as question 1 in
memory, if the peak was below 15,990 MiB.

## What was measured

### Question 1: the build directories on the disk

One request on 12 December, commit 3206ec066 (base a5eeeb347), runs 48920442256 (slice 1: rounds 1 to 6 of both
pieces, its job 2,199 s) and 48924067650 (slice 2: rounds 7 to 12 of `request`, 645 s). Every job passed. The engine
held the NUC 2,867 s in all. `whole` was given no second slice: the declaration's hour would not hold one. These are the
first runs of main's `rust-build` script to pass on the NUC.

Medians of `total`: `whole` 33.80 s (base), `request` 3.96 s. The intervals of `total`, in parts in a hundred off 1,
are worked out from the rows as the engine works them out (the least and the largest of 6 ratios):

| piece | side | after slice 1 (6 rounds) | round 1 | rounds 2 to 6 | after 12 rounds (the engine's) |
|---|---|---|---|---|---|
| whole | twin | -1.67 to -0.08 | -1.67 | -0.53 to -0.08 | |
| whole | candidate | -1.26 to +0.52 | -1.26 | -0.15 to +0.52 | |
| request | twin | -6.16 to +0.48 | -6.16 | -0.25 to +0.48 | -0.25 to +0.22 |
| request | candidate | -6.63 to +0.36 | -6.63 | -0.88 to +0.36 | -0.35 to +0.13 |

Both pieces of `whole` lie within 0.98 to 1.02 after slice 1, and both of `request` do not. Each widest edge is round 1,
where the base ran first: its `whole` took 1.69 and its `request` 6.26 in a hundred more than the median of its rounds 2
to 6. The rest lie within 0.9 in a hundred. Whether the slower first run comes from the disk is not known (a guess:
files of the base, built first, read again from the disk). By the criterion, question 2's run in memory decides.

Time: slice 1's job took 2,199 s, of which the timed runs took 1,060 s by the clock (177 s a round) and the rest,
1,139 s, the checkouts, the page and the builds from nothing of three sides; slice 2's took 645 s, 132 s of it timed
(read from the rows' `took`). A second slice of both pieces would take about 2,200 s, more than the 1,401 s the hour
had left, which is why `whole` stopped at 6 rounds.

### Question 2: the build directories in memory

One request on 12 December with the same arguments, commit 42a5ea8e2 (base 060cf7b62), whose `measure/rust-build`
asks the prepare phase for no room and leaves the scratch where the workflow puts it, in `/dev/shm`. Run 48928070413
failed in the prepare step after 917 s. The base's and the twin's directories of both pieces were built (the sides are
prepared in that order, `whole` before `request`), and building the candidate's `whole`, rustc failed with `No space
left on device (os error 28)` under `/dev/shm/wf-agents-measure-nuc-2/rust-build/candidate/whole`. So one slice with a
request of carry's tests needs more than the 15,990 MiB of `/dev/shm`, and memory gives no interval at all. The sizing
probe was not run, since this run answered what it was for.

## What follows

By the criterion, the disk stays: in memory, one slice does not fit today. On the disk, one slice passed, with `whole`
within 0.98 to 1.02 after the first slice and `request` within it after 12 rounds. The NUC's memory disk is half of its
32 GB of memory, and the sources grew by 39 in a hundred in the 8 days before.
