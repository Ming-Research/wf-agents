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
tries; the view reads the walk once and takes its decision from it; `pending_after` counts the runs and the calls of
the records once each, not once for each run; and the context manager takes the versions of a datum from the view it
already has. Whether a work has ended is still asked of the whole of `decide`, where the engine, the driver and the
spoken text ask it: a function of `decide` that read only the end was written and taken out again, because the deciding
code's interface is to stay as it is.

Readings of the work's own fast runs, in seconds, of the base (`56e7ac26a`, which was main when the work began) and of
the commit that made these changes (`53f9b14dd`), the two requests asked together:

| test | base | after the walk's changes |
|---|---|---|
| every_situation_written_for_the_engineers_flow_is_a_round_of_a_work | 83.3 | 68.4 |
| each_situation_of_a_cell_of_the_engineers_flow_is_written | 74.0 | 55.3 |

That is one pair of readings, not a result. The other tests asked in the same requests were the random histories of
the driver, the engine, the context manager, the flow and the store: in that pair they read 27 to 63 % lower, but for
the driver's many_works (86.7 against 85.9 s), and in the next run of the same code two of them read as high as the
base (34.8 against 30.9 s, and 31.4 against 30.1 s). The machine's load moves a reading by more than these changes did.
The random histories are not in the repository any more (#619 replaced them with direct tests), so nothing is left to
read them again with. **The four changes were not measured one by one**: how much each of the single copy in
`stuck_blocks`, the one Walk of the view, the one reading of the runs and calls in `Tally` and the context manager's reuse
of the view's versions saves has no reading of three, and no median. They are kept because each reads the records fewer
times and gives the answer the old reading gave (tests against the old reading in `crates/decide/tests`), not because a
measurement chose them. The situations' search could not be
timed by its own measure: `[ci.measure.situations-search]` is declared in wf-agents.toml, yet `run_tests` answered
`Nothing was run: the project declares no measurement, so none can be named` to each request that named it (one before
those below, the one on `7370ba16d`, and the one on `9384c8e80`, which ran none of the lint and the six tests named beside
it), so the search was timed by a test instead: see the last section.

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
test build was sixty times it, so the plan's criterion said to change the reading.

### What was done: looking at the two ends of a run

The kept deciding code is not changed: the owner rejected a reading kept beside the records (decision
`the-deciding-code-reads-the-whole-records`, since replaced by
`the-deciding-code-reads-the-records-through-a-kept-index`) and a function of the deciding code that gives the decision at every place
in one pass, and said the bar is only for a rough look at where the time went and needs no exactness (decision
`the-time-bar-looks-at-the-ends-of-a-run`). So the bar decides less often. `stretches_to` lists the times at which what
holds the work may change, as before. Whether something of the work ran at a time, whether the time is inside the work's
span, what the engine held back for the host, the work's own pause (the latest of its pauses and lettings on before the
time, read from the few pauses and not from the records), the pause of everything, a stop, what held a service's rounds
and the turn are still worked out at every time, exactly, since they cost little. What the records decide, which is the dear
part, is looked at for a run of times in a row that are all waits and are alike but for the records before them: at the
run's two ends only; where the two ends are the same wait the times between take it; where they differ the run is cut
at its middle and each half is looked at in the same way, down to two neighbours (`Waits::wents`). A work that ended keeps
its stretches by that reading at every time its waits may change at (`time::stretches`). The bar of a work going on asks
the same reading (`Waits::wents`) at the middle of each of its cells that less than half ran, where before it asked the
exact reading (`Waits::at`) for each such cell. The bar is given only the cells' times that wait, so a run also ends where a round of the work ran between two
times given, whether or not a time given falls in it; else the waits either side of a round are one run, and where
its two ends are alike the wait between them is drawn as theirs. The next section gives why it does not read the stretches the kept bar is made of.

Readings of the same scratch work as above (a work the engine paused after its second failed round, N writes ten
milliseconds apart after it), the exact reading (`Waits::at` at every time, which the tests keep as the oracle) and the
looking (`Waits::wents`) in one test, in three requests on commit `c9ddd3c14` (not kept), in milliseconds:

| writes | exact reading | looking | decided by looking |
|---|---|---|---|
| 100 | 4.0, 3.9, 3.9 | 0.1, 0.1, 0.1 | 4 |
| 1,000 | 708, 1,563, 705 | 2.3, 6.3, 2.2 | 4 |
| 2,000 | 4,603, 7,796, 4,587 | 7.1, 11.6, 7.1 | 4 |

The same work read again on the final code, which has the rule that a round between two times given ends a run (a
search of the sorted stretches for each pair of times), by the same scratch test in three requests on a commit made
from `62589e0b0` (not kept, not on the branch), in milliseconds:

| writes | exact reading | looking | decided by looking |
|---|---|---|---|
| 100 | 4.1, 4.1, 4.1 | 0.1, 0.1, 0.1 | 4 |
| 1,000 | 748.3, 755.6, 746.8 | 2.4, 2.5, 2.4 | 4 |
| 2,000 | 5,193.3, 4,950.2, 4,892.3 | 7.4, 7.7, 7.7 | 4 |

The medians of the looking, 0.1, 2.4 and 7.7 ms, are within the spread of the readings before the rule (0.1, 2.3 and 7.1
ms, where the three readings at 1,000 writes were 2.3, 6.3 and 2.2): the rule did not make the reading dearer in a way
these readings show. The exact reading is 1.0 to 1.1 times what it was before in the same pairs, which is the machine.

The criterion written before, at most 100 ms for the 2,000 writes (median of three), holds: 7.1 ms against 4,603. The
exact reading read the same as before the change at 100 and 1,000 writes (4.0 and 707 against 6.4 and 707), and the
looking is below it at both. The reading no longer grows with the square of the records: the looking is the same four
decisions at every size and its time is the read of the times themselves. The exact and the looked wait are equal at
every time in the tests that build works without a change that comes and goes between two looks (`a_long_wait_of_many_...`,
`a_wait_between_two_rounds_...`, `a_pause_a_stop_and_a_turn_inside_a_long_wait_...`).

What it gives up: a wait that began and ended between the two ends of a run, leaving the work waiting as it was, is not
seen; a change that is seen is seen at its time (`a_run_whose_ends_differ_is_cut_down_to_its_change_...` shows both).

The three largest real works were not read: their records cannot be built by a test from the store's tables here. From
what the store keeps of the works that ended: work 45 kept 23 wait stretches and work 532 kept 87 (472 and 861 stretches
in all, most of them tools and models); work 274 has not ended and keeps none. A wait stretch is a run, which costs one or
two decisions, and a change inside it that the records decide a further eleven or so; a change of an outside span, a stop,
a hold or a turn ends a run without a decision. So work 45 is some 25 to 50 decisions and work 532 some 90 to 200, against
426 and 1,545 before, which at the cost the table above gives for a decision (3 microseconds an entry) would be under a
second for the largest in this profile and well under 100 ms in a release build. This is an estimate, not a reading: the
criterion of 100 ms for the real works is not shown.

### What the bar of a work going on takes

The page reads the bar of each work going on at each look. The question is whether reading it by looking costs no more than
the exact reading for each cell, as it was (at most 96 cells, each decided on its own), and whether reading the whole of
`time::stretches` would. Four constructed works of one flow, read by a scratch test that failed on purpose with the numbers
(commit `25f05e3b1`, not kept): a work whose round fails and is let on again a second later, again and again, with some
writes written in each wait. Each work was read in three requests of three readings each. The table gives the number of
decisions on the records, then each request's median in milliseconds (the second and third requests read slower and spread more, by up to 1.6 times). Three ways of reading the bar's cells, each on a fresh `Waits`,
the looking being given only the middles of the cells that wait, as the bar gives them; no cell differed between the three
ways in any reading.

| work | moments | one cell at a time (main's way) | the whole of `stretches` | the middles of the cells that wait, by looking |
|---|---|---|---|---|
| 87 waits, 0 writes each | 175 | 48: 3.6, 4.7, 3.6 | 87: 6.6, 9.0, 6.4 | 48: 3.5, 5.8, 3.5 |
| 87 waits, 10 writes each | 1,045 | 48: 29.3, 46.8, 32.5 | 174: 106.1, 166.8, 124.9 | 48: 29.4, 44.9, 30.2 |
| 87 waits, 25 writes each | 2,350 | 48: 124.4, 125.1, 193.3 | 174: 447.7, 454.8, 770.9 | 48: 124.2, 125.2, 221.5 |
| 20 waits, 25 writes each | 541 | 46: 11.8, 12.0, 17.5 | 40: 10.4, 10.5, 16.3 | 40: 10.1, 10.2, 15.2 |

The whole of `stretches` is dearer than one cell at a time on a work of many waits: it decides the two ends of every
wait, 174 decisions where the bar had 48, at 3.6 times the time on the third work. Read so, the page would be slower on
exactly the works with most waits, so the bar of a work going on does not read it. The looking at the cells' middles
makes no more decisions than the cell-by-cell reading and takes the same time within the spread of the machine (0.97 to
1.0 of it on the first three works in the first request), and fewer where a run holds more than one cell: 40 decisions
against 46 on the fourth, which is 0.86 of its time. On the first three works each wait is shorter than a cell and a
round lies between any two cells that wait, so every cell that waits is a run of its own and there is nothing to save. Where a long wait holds many
cells, the looking decides the two ends of it and not each cell (`the_waits_at_the_middles_of_a_bars_cells_...` bounds
the decisions at a quarter of the cell-by-cell reading on a work with a record every hundred milliseconds); no reading of the time on a work
of that shape was taken. A work that ended keeps its stretches once, as it ends, so its cost is not paid at each look.
These are works the tests build; the three largest real works were not read (see above).

## What this work did not keep

Three things were tried and are not in the code. Two attempts to take the waits of tests out of their time were replaced
by main's own way before they were merged, and a third gained nothing:

- The four tests of carry's `real` module that waited ten seconds for a round tried again: a clock that passed the loop's
  waits of ten seconds or less at once, through a new `sleep` of `service::Clock`. They read 10.5 s each before, and
  0.3 to 0.45 s with the clock. Main's tests now move the clock the loop reads and tell the loop its wait is due
  (`Real::pass_the_wait`), which reads the same time without a method on the interface.
- The host's waits for a run (the time a run may take, the window before the runners are asked after): read from
  `Clock::now` and waited by `Clock::sleep`, with a clock the tests moved, so that nine tests of 1.2 to 1.8 s each did not
  wait. Main's tests now stop the runtime's clock once the runs are asked for, after which the host runs no git. The host
  reads the runtime's own monotonic time, which is the right one for a time a run may take; the wall clock of
  `Clock::now` can jump.
- The key of the witness search read the records twice where no round is under way (`decide` and then `decide::versions`);
  taking both from one `decide::view` was tried, with a test that the view's latest version of each block was the records'
  alone at every step of the decide tests, and taken back, because it gained nothing the search shows. A scratch test ran
  `witness::search` on the engineer's flow with 3,000 rounds (2,412 states kept), in three requests on each commit, in seconds:

  | commit | total | key | enter | engine |
  |---|---|---|---|---|
  | `4d130b7a1`, the key as it was | 13.107, 12.807, 17.512 | 2.446, 2.410, 3.277 | 3.556, 3.506, 4.731 | 0.735, 0.702, 0.923 |
  | `2c6609434`, the key from one view | 12.873, 13.017, 13.004 | 2.496, 2.522, 2.511 | 3.526, 3.518, 3.492 | 0.705, 0.714, 0.709 |

  The key is 19 % of the search (2.446 of 13.107 s at the median), over the 5 % under which the step was to be dropped, and
  the criterion written first, the head's total at most 80 % of the base's, was not met: 13.004 against 13.107 s. It
  could not have been met by the key alone, whose whole time is 19 %. Most keys are made where a round is under way, which
  the change leaves, and in which `situation`, `begins` and the version reads each read the records. `enter` is 27 % of the
  search and was not looked at. The measure `situations-search` was refused by the engine, as above.
