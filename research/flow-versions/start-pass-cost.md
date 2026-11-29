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
