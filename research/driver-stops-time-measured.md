# Where the time of the driver's stops history goes, and how its tests were cut, measured on 2026-12-04

Whom it serves: the nightly group `driver-stops` in `.config/nightly.toml` and whoever next changes the history in
`crates/driver/tests/all/driver/stops.rs`, its cases or the number of its tests. It is kept until that file's cases are
dealt out by another rule.

The readings are of the fast workflow's runs of #695's branch (the engine's `run_tests`), each test run by name with
other tests of the file beside it, so each carries the load of a runner with several tests at once.

## The question and what would answer it

The test `a_history_stopped_at_any_call_of_the_store_ends_as_it_does_with_no_stop` ran 4.6 to 6.7 s in merged checks, and
reached the 9 s stop of the full workflow once. Where does its time go, and what division into tests keeps every call
of every step cut and takes each test far from 9 s?

The first plan had a second step: compile the flows once per process, if the setting up of a play were a large part of
it. It would be taken back if one play's median did not fall clearly. It was not made: see the readings below.

## What was measured

Probes, run three times and twice and then removed, timed the pieces of the old test with `Instant` (the figures are
the range of their runs):

- Setting up a play: the flows 2.0 ms, the flow `deliver` 1.1 to 1.6 ms, a whole `H::new` 6.1 to 8.8 ms.
- The history with no stop, the harness checking after every call: 0.43 to 0.57 s (51 steps). Of it, 52 checks took
  0.36 to 0.46 s, so the same history with no checks takes about 0.1 s.
- Largest number of calls of the store a step makes: 5 (51 steps make at least 1 call, 15 at least 2, 13 at least 3,
  3 at least 4, 2 at least 5).
- A play cutting the first call of every one of the 51 steps with the store failing: 1.34 to 1.46 s, with 51 stops;
  cutting the fifth call (2 steps): 0.125 to 0.142 s. Cutting by the process stopping: 1.34 to 1.43 s, 51 stops.
- Where those 51 stops took their time (the play at the first call, failing): the driver's opening anew 0.69 to
  0.73 s of it (the driver's own opening 0.46 s, the store's 0.03 s, what the harness asks of the opening the rest),
  the check after the stop 0.43 to 0.44 s, the letting on 0.13 s: about 25 ms for each stop, of one core. These are
  of the second probe's two runs.
- Over every case, 84 steps are cut in each way, 168 stops, so the stops cost about 4.2 s and the 10 plays that cut
  something about 1 s more of replay: the 4.6 to 6.7 s the test took.

## What was concluded

- The compile-once step was not made: the setting up of a play is 6 to 9 ms of a play that takes 0.1 s with no checks,
  and no change of it could move the number the division is made for.
- The stops are the cost, and every stop is a case: the time of a test cannot go below one play with no stop (0.1 s,
  for what the history must end as) and one play that cuts (0.1 s) plus 25 ms for each step it cuts. So 200 ms for
  each test cannot be reached by any division: the least test, a play that cuts two steps, took 0.125 to 0.142 s with
  no play for what it must end as beside it.
- The cases are cut into plays of at most 17 steps, each cutting every few-th of the steps that make `n` calls, so that
  each play still cuts steps after the cuts of earlier steps, and dealt to ten tests, each taking the dearest case
  left to the share that has least. A play that cuts every step at once, as the old test did, is 1.4 s for the first
  call alone.

## The tests after the division

Median of three runs of the whole group together (13 tests at once, on the fast workflow), in ms:

| test | ms |
| --- | --- |
| share_00 | 839 |
| share_01 | 838 |
| share_02 | 900 |
| share_03 | 849 |
| share_04 | 810 |
| share_05 | 557 |
| share_06 | 978 |
| share_07 | 902 |
| share_08 | 772 |
| share_09 | 844 |
| the history with no stop ends the same checked after every call or not | 873 |
| a store failing at the second call of steps is both kept and not kept by the driver | 689 |
| every share of the cases of a stopped history has a test | 5 |

The first three runs of an earlier division, 12 tests of at most 12 steps a case, took 527 to 860 ms; the ten tests
of 17 steps took the same at the longest and fewer processor seconds, since each test plays the history with no stop
once more than the old test did.

## After main's history moved its works

Main added a step to the history that stops the engine and starts it again on a later version of the flows (#670).
The probes above, the 168 stops and the 25 ms a stop are of the history before that step. After merging it (commit
16b6df028), three runs of the 13 tests together gave these medians, in ms: share_00 589, 01 900, 02 882, 03 622, 04 677,
05 803, 06 926, 07 927, 08 620, 09 1008, the history checked or not 1060, the two kinds of stop 540, the guard 4. Over all
the readings of this work's runs (10 to 12 each) the medians are 625 to 882 ms for the ten shares, 727 for the history
checked or not and 523 for the kinds. The shares were not made again for the step; the count of stops and the cost of a
stop after it were not measured.

## What it does not show

- No reading was taken with one test alone on a runner, so the figures include the load of the others.
- The time of the stops (25 ms each) rests on one probe of one play; it was not measured at other histories.
