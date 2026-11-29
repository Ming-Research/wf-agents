# What reading a work's time takes now that each wait on the outside is told by its cause

Research for the item that draws every wait of a work's time bar by its cause. The review of that change asks whether
reading what a work's time went to (`driver::time::stretches`) takes longer than it did, since each decision at a place
of the records now also asks which stretch of the outside holds the cell and reads the held calls' waits. The note is kept
until the way the bar decides what a work waited for changes again, when the numbers of that change replace it.

## Question

Does `stretches` on the branch take longer than main's, for the same work, at 20, 100 and 200 waits (the sizes of
`research/flow-versions/bar-cost.md`)?

## Comparison

One test of `crates/driver/tests/driver`, kept for one run on each commit and not merged, builds a work of the plain flow
whose writer's round fails `n` times (a failure no one shares, so each wait is read as the same kind on both), the owner
letting it on after each failure, and lets it merge. For `n` = 20, 100 and 200 it times nine readings of the work's time
by `driver::time::stretches` on the same work and reports the median, the lowest and the highest. The shared stretches
(`outage::outside_spans` on the branch, `Driver::shared_waits` on main) are worked out once before the readings, as a
start works them out once for every work. The two commits differ in the code and in the one line that gives `stretches`
the shared stretches. Both run in CI, which builds the project's own crates unoptimized, on the same kind of runner, so
the times overstate what the installed engine takes; both are built alike, so the ratio holds.

## Rejecting result

Written before the run. The change is rejected on its cost if the branch's median at any of the three sizes is more than
twice main's median at that size: a work's bar is read at most once in 30 seconds while the work is seen, and a reading
that takes twice as long is a cost the owner is to weigh. Then the numbers go to the owner, and the change is not
altered on the writer's own account.
