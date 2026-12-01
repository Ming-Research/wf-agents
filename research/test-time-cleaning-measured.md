# What the cleaning of the slowest tests took, and what it did not

For: whoever judges the work on the item "press down the slowest tests and each round's reading of the records" (#392)
and whoever takes up what it left open (item 627 holds the line afterwards).
Kept: until the line of a test's time holds by itself (item 627), git keeping it.
Written: 2026-11-30. The numbers are readings of the engine's store (`timed_tests`) on that day: the means of the readings
of the full checks of other works are "before", the readings of this work's own fast runs are "after". A fast run
shares its machine with other runs, and one test's readings differ by up to five times
(research/test-times-measured.md), so a difference under that spread is no result. Nothing was written down beforehand
that a reading would reject for the walk's changes, so those readings are exploratory; the clocks of the tests are not:
a test that waits does not wait any more, or it does.

## The tests above five seconds, one by one

Before: the mean over the 19 latest merged checks, in seconds. What was done is the commit's change; where it is a group,
the test runs every night and before a merge that changes what the group reads (`.config/nightly.toml`).

| test | before | what was done |
|---|---|---|
| `driver::histories` many_works | 63.4 | group `histories` |
| `context::histories` every_round_is_filled | 30.2 | group `histories` |
| `driver::driver` stops::a_history_stopped_at_any_call | 26.4 | group `histories` |
| `engine::engineer` random_works | 25.0 | group `histories` |
| `driver::driver` outage::no_round_is_handed_out | 24.5 | group `histories` |
| `flow::explored` the_engineers_flow_keeps_every_property | 19.2 | group `histories` |
| `carry::gate` a_measurement_waits | 12.6 | group `gate` (the other test of the file, 4.7 s, with it) |
| `carry::real` four tests that wait ten seconds for a round tried again | 10.5 to 10.6 | a clock that passes the loop's waits of ten seconds and less at once |
| `engine::questions` questions_and_answers_at_any_step | 8.4 | group `histories` |
| `store::store` histories::a_work_saved_at_every_step | 5.7 | group `histories` |
| `driver::driver` attention::lines_past_the_most | 7.9 (three readings) | no such test is on main at the start of the work |

Every history above reads a work's whole records at every step, and each test counts the cases it reached and fails where
one went unreached, so fewer seeds or steps would reach fewer of them: the walk's repeated reads were taken out first
(below), and what stayed over five seconds went to a group, with no seed, step or count lowered.

### The four tests that waited ten seconds

Each of them has a round that fails in passing, which the loop tries again after `decide::run::FIRST_WAIT` (ten
seconds). The loop waited for it as it waits for everything: through the `Clock` of `crates/service`, whose real sleep is
the runtime's. The clock these tests give the loop (`Skipping`, `crates/carry/tests/real/main.rs`) passes at once every
wait of ten seconds or less and adds it to the time the work's records read, and waits as asked for the longer ones
(the loop's checks and the keep-warm pings of the sessions): passing those too gave the fake program calls of their
own, which the tests do not expect (the first try of the change did, and the three tests failed reading
`1-2.message.md`).

Before, over 133 to 135 readings of full checks of other works: 10.46 to 10.58 s mean, 10.17 s the least, 11.4 s the
most. After, in one fast run of the work: 0.31, 0.33, 0.44 and 0.41 s.

### The tests of item 7 that wait for a time limit

Before (mean, readings in full checks of other works), in seconds: `queued::a_started_run_whose_jobs_wait_for_a_runner`
1.49, `queued::a_run_queued_again_after_a_job_ran` 1.43, `queued::a_run_queued_longer_than_the_time_it_may_take` 1.40,
`ended::each_full_run_keeps_its_own_clock` 1.36, `fast::a_measurement_cancelled_by_its_limit` 1.28,
`queued::a_started_run_whose_jobs_wait_where_no_runner_is_online` 1.28, `a_full_run_past_its_time_is_cancelled`
1.18 and 1.17 (two tests), and `gh::release` a_call_that_never_ends 1.83.

None of them is paused or given a clock. The runtime's time was paused after the set-up of six of them (after
`hub.committed()`, the last thing each does with git before the check) and the readings were:

- Five of the six failed at once with `git did not end within 900 seconds` (run of commit `c736c79b1`), as did the loop
  test of queued.rs in the run of `3e674832c`: the code under test runs git while it waits, and the runtime moves paused
  time on at once while it only waits for a real process, so the time limit of git ran out.
- `ended::each_full_run_keeps_its_own_clock`, in which the host seems to run no git after the pause, read 0.19, 0.28,
  0.29 and 0.07 s in four runs, and failed in the fifth, 0.39 s, on the commit that merged main's change of how git is
  started: `60s passed and still not: GitHub asked for 3 runs` from the helper `until`, which sleeps 5 ms at a time up
  to a bound of 60 s: with git running, the paused time went on to the bound before the fake GitHub was asked. A test
  that passes four times in five on the same code is a fault of the test (docs/testing.md, layer 9), so it was put back
  as it was on main.

A test of these that waits for a limit of the host's own cannot be made not to wait by the runtime's clock; it needs the
host's wait loop (`fast.rs`, `looks.rs`) to read the time from an interface, about 55 places in the host, its fake and
its tests.

## What the changes to the walk did

The change reads a work's records fewer times in one decision, each with the same answer (tests against the old
reading in `crates/decide/tests`): `stuck_blocks` copies the records once for each call and not once for each block it
tries; the view reads the walk once and takes its decision from it; the engine's `end_of` takes a check and one reading
of the end, and `pending_after` counts the runs and the calls of the records once each, not once for each run; and the
context manager takes the versions of a datum from the view it already has.

Readings of the work's own fast runs, in seconds, of the base (`56e7ac26a`, which is main when the work began) and of
the commit that made these changes (`53f9b14dd`), the two requests asked together:

| test | base | after the walk's changes |
|---|---|---|
| every_situation_written_for_the_engineers_flow_is_a_round_of_a_work | 83.3 | 68.4 |
| each_situation_of_a_cell_of_the_engineers_flow_is_written | 74.0 | 55.3 |
| outage::no_round_is_handed_out | 38.7 | 27.6 |
| stops::a_history_stopped_at_any_call | 37.1 | 24.7 |
| every_round_is_filled | 30.9 | 21.6 |
| random_works (engine) | 30.1 | 19.8 |
| the_engineers_flow_keeps_every_property (flow) | 30.0 | 21.9 |
| histories::a_work_saved_at_every_step | 11.5 | 4.3 |
| questions_and_answers_at_any_step | 7.9 | 4.5 |
| many_works (driver) | 86.7 | 85.9 |

The commit that came next (`e1b9b6fb9`, the same code) read 34.8 s for every_round_is_filled, 31.4 for random_works, 9.2
for the store's and 6.6 for the questions', as high as the base: the machine's load moves a reading by more than these
changes did, so only the situations' two tests (82 % and 75 % of the base in one pair of readings) and many_works, which
did not move at all, are read as anything. The situations' search could not be timed by the measure that item 4 of the
plan names: the project declares no `[ci.measure.*]` for it.

The many_works history did not come down because of the walk: the time bar it draws at each step is not where its time
goes. 2113 bars were drawn in its histories, the median of them reading 11 entries and 4 moments in 73 microseconds and
the largest 93 entries and 54 moments in 359 microseconds (a test build).

## What the time bar's reading would cost the largest real work

`Waits::at` copies the records before each moment it reads and walks the copy. The largest real work of the store
(work 274) has 1551 moments and 1427 entries in its tables of runs, rounds, returns, calls, writes and finishes. At 0.07
to 0.12 microseconds for each entry and moment, which the bars above read (359 microseconds for 93 by 54, 412 for 74 by
45), a full reading of it comes to 160 to 270 ms in a test build. No release build was read, and no work of 1000 or
10000 entries was made, so whether the reading is over the 100 ms the plan took as the line is not decided by these
numbers; the code is as it was.

## What this work did not do

- Stream pricing (`Stream::cost` and `unpriced` per line, 11.64 ms at 100 calls and 185.89 ms at 500,
  research/stream-cost-per-line.md): a call's price can change until its span is closed by a result, and what the program
  has learned of a model's price (`learned`) can change it mid-stream, so which calls can no longer change is not known
  to the carrier from the reader's calls and results alone; it needs the reader to say it, which is a change of
  `crates/program`'s interface.
- The console's browser tests: the 10 slowest read 18.4, 8.3, 6.6, 6.2 and 5.1 s (five of them above five seconds), and
  one 60.6 s and failed, in the run of `3e674832c`, before main's change of how the lights are drawn (#604); no run
  after it was read, and where each spends its time was not measured.
