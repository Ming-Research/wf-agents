# What reading a work's records fewer times, pricing a stream by the calls a line changed, and the time bar's reading took

For: whoever judges the work on the item "press down the slowest tests and each round's reading of the records" (#392)
and whoever takes up what it left open.
Kept: until the reading of the records is changed again, git keeping it.
Written: 2026-12-02. Every time is a reading of the project's fast CI in its test profile (unoptimized), on a machine
other runs share, where one test's readings differ by up to five times (research/test-times-measured.md): a difference
under that spread is no result. The numbers marked as before were read on earlier days, on other commits, and are
not paired with the later ones by the machine.

## What the walk's changes did

The change reads a work's records fewer times in one decision, each with the same answer (tests against the old
reading in `crates/decide/tests`): `stuck_blocks` copies the records once for each call and not once for each block it
tries; the view reads the walk once and takes its decision from it; the engine's `end_of` takes a check and one reading
of the end, and `pending_after` counts the runs and the calls of the records once each, not once for each run; and the
context manager takes the versions of a datum from the view it already has.

Readings of the work's own fast runs, in seconds, of the base (`56e7ac26a`, which was main when the work began) and of
the commit that made these changes (`53f9b14dd`), the two requests asked together:

| test | base | after the walk's changes |
|---|---|---|
| every_situation_written_for_the_engineers_flow_is_a_round_of_a_work | 83.3 | 68.4 |
| each_situation_of_a_cell_of_the_engineers_flow_is_written | 74.0 | 55.3 |

That is 82 % and 75 % of the base, in one pair of readings. The other tests asked in the same requests were the random
histories of the driver, the engine, the context manager, the flow and the store: in that pair they read 27 to 63 %
lower, but for the driver's many_works (86.7 against 85.9 s), and in the next run of the same code two of them read as
high as the base (34.8 against 30.9 s, and 31.4 against 30.1 s). The machine's load moves a reading by more than these
changes did, so only the situations' two are read as anything. The random histories are not in the repository any more
(#619 replaced them with direct tests), so nothing is left to read them again with. The situations' search could not be
timed by its own measure: the project declares no `[ci.measure.*]` for it.

## What pricing a stream by the calls a line changed took

`Stream::line` kept every call's price and the stream's sum as the lines came, and priced again only the calls from the
first that a line changed, which the reader says (`program::Line::calls_from`); `cost()` and `unpriced()` read what is
kept. The question and the stream are those of research/stream-cost-per-line.md: the fixture
`crates/carry/tests/fixtures/stream.jsonl`, its first call repeated N − 1 times, and on every line that changes what the
stream holds, `unpriced()` and then `cost()`. The criterion written before: at 500 calls the loop takes at most 5 times
what it takes at 100, as a loop linear in the lines does, where main's grew 16 times.

Read in the fast CI, 5 samples each, by a test in `cli.rs` that failed on purpose with the numbers and is not kept: on
commit `8c086fd9b` at 100 and 500 calls, and on `59dd7f750`, which has the code of the final commit, at 100, 500 and
2,000 calls (the run that tells whether the last 1,500 calls cost more than the first):

| commit | N calls | lines | changed | median, ms | samples, ms | cost |
|---|---|---|---|---|---|---|
| `8c086fd9b` | 100 | 1,812 | 717 | 6.46 | 6.72, 6.46, 6.45, 6.50, 6.42 | 2614 |
| `8c086fd9b` | 500 | 9,012 | 3,517 | 32.83 | 32.96, 32.83, 32.80, 32.78, 32.87 | 2614 |
| `59dd7f750` | 100 | 1,812 | 717 | 6.63 | 8.78, 6.64, 6.54, 6.63, 6.54 | 2614 |
| `59dd7f750` | 500 | 9,012 | 3,517 | 33.29 | 33.45, 33.20, 33.29, 33.29, 33.33 | 2614 |
| `59dd7f750` | 2,000 | 36,012 | 14,017 | 151.39 | 151.52, 151.39, 151.25, 151.41, 150.61 | 2614 |

The count of changed lines and the cost are main's. **The criterion is missed**: the ratio of 500 calls to 100 is 5.08
on the first commit and 5.02 on the second, over the 5 it asked for by 1.6 % and 0.4 %, with samples that spread by under
1 % so that the miss is not noise. The lines grow 4.97 times; the time for a line is 3.66 microseconds at 100 calls, 3.69
at 500 and 4.20 at 2,000, so what is left is a growth of 15 % of a line's time over a twentyfold growth of the calls,
whose cause was not looked for (no reading took the reader's own part alone). Main's loop took 16 times as long at 500
calls as at 100, which a term in the square of the calls does; this one grows by a few percent, and the change is kept
for that, not because the criterion held. Main's own readings (11.64 and 185.89 ms, same fixture) were taken on another
day and machine, so the 1.8 and 5.6 times lower times are not a pair. The cost and `unpriced()` kept equal pricing every
call again at every line of the fixture with 30 calls, and of orders in which an earlier call changes after later ones
began (`cli::tests::the_cost_kept_as_the_lines_come_is_what_pricing_every_call_again_gives`).

## What the time bar's reading costs a work that waits

`Waits::at` decides what a work waited for at a moment on the records before the moment, and the bar reads every moment
of a stretch nothing ran in (`stretches_to`). The reading below is one `stretches_to` of a work the engine paused after
its second failed round, which leaves it waiting, to which N writes of its request are then added, ten milliseconds apart: each write is a moment
of its own, nothing runs, and so every moment is one decision on a copy of the records before it, the worst case of a
work in which everything after a point is a wait. Three readings of each, by a scratch test that failed on purpose with
the numbers (commit `8c086fd9b`, not kept):

| writes | moments | entries | readings, ms |
|---|---|---|---|
| 100 | 105 | 101 | 6.4, 4.0, 4.1 |
| 1,000 | 1,005 | 1,001 | 707, 706, 707 |
| 2,000 | 2,005 | 2,001 | 4,617, 4,589, 4,588 |
| 4,000 | | | not read: the run was stopped after 124 s |

The time for a moment is 0.04 ms at 100 entries, 0.70 at 1,000 and 2.29 at 2,000: the reading grows with the square
of the entries and a little over, since one decision over the records before a moment is itself a read of all of them.
The earlier bars read from the driver's histories (11 entries and 4 moments in 73 microseconds, the largest 93 entries
and 54 moments in 359) gave a straight line from 0.07 to 0.12 microseconds an entry, which these readings reject.

Where a moment's time goes was read on a work of 2,001 entries, with 20 repeats of each, on commit `59dd7f750` (a scratch
test that failed on purpose with the numbers, not kept; exploratory, no criterion was written down for it): the copy of
the records before the moment (`Records::before`) 0.131 ms, the decision on the copy (`decide_in`) 6.322 ms, and the
whole of `waited` for the moment 6.383 ms. The copy is 2 % of a moment, so taking it away cannot bring a reading down by
more than 2 %: what a moment costs is the decision's own read of the records.

The three largest works of the store, read by a query of its tables on the moments no round ran in: work 45 has 1,404
moments in its span, 426 of them waiting, and 541,543 entries summed over the waiting moments' places; work 274, 1,530
moments, 356 waiting, 550,184; work 532, 2,084 moments, 1,545 waiting, 2,813,540. The synthetic work of 1,000 writes sums
about 505,000 entries over its moments and took 0.7 s, so works 45 and 274 would take about 0.7 s in this profile, and
work 532 (2.8 million, past the 2.0 million of the 2,000 writes, which took 4.6 s) over 6 s. The profile builds the
project's own crates without optimisation; no release build was read. The line the plan took is 100 ms for one full
reading of the largest real work, a release reading being taken only where the test build is within three times it: the
test build is sixty times it, so **the plan's criterion says to change the reading**, and the code is as it was.

Why it is as it was: the only change that takes a moment's cost below the decision's read of all the records is for the
decision not to read them all again at each moment, which is a reading of the records kept and added to as each record
comes, or a function of the deciding code that gives the decision at every place in one pass. The owner rejected the
first for the deciding code (decision `the-deciding-code-reads-the-whole-records`), and the second changes the deciding
code's interface, which the owner's answer to `incremental-reading` leaves as it is. Which of the two, or neither, is for
the plan to say; it is put as a doubt of the plan. What the system view keeps already (`driver::time::Decided`,
`crates/web/src/system.rs`) makes a reading there decide again only the moments after the last reading; the page of one
work (`crates/web/src/works.rs`) keeps nothing between readings.

## What this work did not keep

Two attempts to take the waits of tests out of their time were made, and main's own way replaced them before they were
merged, so neither is in the code:

- The four tests of carry's `real` module that waited ten seconds for a round tried again: a clock that passed the loop's
  waits of ten seconds or less at once, through a new `sleep` of `service::Clock`. They read 10.5 s each before, and
  0.3 to 0.45 s with the clock. Main's tests now move the clock the loop reads and tell the loop its wait is due
  (`Real::pass_the_wait`), which reads the same time without a method on the interface.
- The host's waits for a run (the time a run may take, the window before the runners are asked after): read from
  `Clock::now` and waited by `Clock::sleep`, with a clock the tests moved, so that nine tests of 1.2 to 1.8 s each did not
  wait. Main's tests now stop the runtime's clock once the runs are asked for, after which the host runs no git. The host
  reads the runtime's own monotonic time, which is the right one for a time a run may take; the wall clock of
  `Clock::now` can jump.
