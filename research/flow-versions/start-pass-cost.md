# What reading an ended work's time again at each start takes, by how many waits it has

Research for the item that draws every wait of a work's time bar by its cause. The engine reads again, as it starts,
what the time of each work that ended on the installed version went to (`Driver::keep_times_again`), and keeps it once
more where the reading differs from the latest kept. This note serves the review of what that costs at each start, and
is kept until the reading changes again; then it is replaced by the numbers of that change.

## Question

Each start reads again every ended work on the installed version, and a work with many waits costs more to read: each
wait is decided over the records before its place (`research/flow-versions/bar-cost.md`). Does the extra pass at each
start take longer than what the start already spends on the same works, at the size of the largest works in the owner's
store?

## Comparison

A test of `crates/driver/tests/driver`, kept for one run and then reverted, builds a work of the plain flow whose
writer's round fails `n` times, the owner letting it on after each failure, so that it has `n` waits, and lets it merge.
For `n` = 100 and 200 (and 20, for the trend) it times nine runs of each of two things on the same work, and reports the
median, the lowest and the highest of each:

- load: the store's read of the work's records (`Store::load`), which each start does for every work, ended or not;
- pass: the reading of the work's time (`driver::time::stretches`) and its comparison with the latest kept, which the
  added pass does for each ended work on the installed version.

It runs in CI, which builds the project's own crates unoptimized, so both times overstate what the installed engine
takes; the two are built alike, so their ratio holds.

## Rejecting result

Written before the run. The added pass is rejected if, at 100 or at 200 waits, the median of the pass is more than the
median of the load: a start that reads again every ended work would then take more than twice what it takes to read
those works from the store. Then the numbers go to the owner, and the pass is not changed on the writer's own account.

## The run

Run 46217287605, on 77f270bf2, which is the branch's code with the measuring test added (`start_pass_cost.rs`, in that
commit and the one before it, and removed in the commit after it). Nine runs of each, on a work of the plain flow with
`n` waits, merged, on the unoptimized build of CI:

| waits | moments | stretches | pass median (min, max) | load median (min, max) | pass / load |
|---|---|---|---|---|---|
| 20 | 46 | 42 | 0.312 ms (0.279, 0.322) | 1.125 ms (1.088, 1.314) | 0.28 |
| 100 | 206 | 202 | 2.226 ms (2.134, 4.183) | 2.445 ms (2.084, 3.684) | 0.91 |
| 200 | 406 | 402 | 6.715 ms (6.653, 6.919) | 2.992 ms (2.912, 3.424) | 2.24 |

The shared stretches of all works (`outside_spans`), which a start works out once for every work, took 0.002 ms, 0.006 ms
and 0.010 ms for the one work of each store.

At 100 waits the median of the pass is below the load's; at 200 waits it is 2.2 times the load's, which is the result
written above to reject the pass. The reading of a work's time grows with the square of its waits
(`research/flow-versions/bar-cost.md`), the store's read with their number. So the pass is rejected by its own
criterion at the size of the largest works in the owner's store, and the question of keeping it, with what it costs, goes
to the owner; the approach is not changed on the writer's own account.
