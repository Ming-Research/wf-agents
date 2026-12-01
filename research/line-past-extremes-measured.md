# A line that individual extreme rounds cannot raise (item 425)

Question: which way of drawing a history's line (a) stops being lifted by one or a few extreme values and (b) still gives
a line that a run of calls-only runs can be judged by? Compared: the line on main, `2 × largest − median`
(`crates/driver/src/history.rs`, `line`), and `2 × P95 − median`, where P95 is the largest value left after the top
`ceil(n / 20)` values (at least one) are set aside. Also the 99th percentile alone, for the number of values it would flag.

Rejecting criterion, written before the measurement: the main line is rejected if it flags no value of a history that
holds extremes; the new line is rejected if it flags more than about one value in twenty of a history, which is what a
line at the 95th percentile alone flags.

Data: the engine's store on 2026-11-30, 258 works, every finished run. The lines are worked out once over each cell's
whole history, not as the history grew, so they say how a line of each kind sits on this history, not what it would
have done on each day. Values are for cells with at least 19 values.

## Runs in a row that ask for calls and deal with nothing

A streak is counted as the walk counts it (`at_limit` in `crates/decide/src/walk.rs`): the runs of one cell in a row, after
the owner's latest let-go, each of which asked for calls (a call made after the run's last round returned and before
it finished) and dealt with nothing. A streak counts as history only where a run of the cell that is not such a run
ends it; one the owner let go on, or that is still going, does not.

Query: each finished run of a cell is marked `calls-only` or not, with the owner's let-go as a break of its own;
the runs are numbered in order per (work, cell), a group changes at each break, and each group's `calls-only` runs are
counted where the break that ends it is a run.

Cell `I1`: 1,107 streaks; median 2, 95th percentile 10, 99th percentile 20, longest 36; 5 more streaks were cut by the
owner's let-go. Other cells: `R1` 179 streaks, longest 20; `T4` 172, longest 11; `D1` 27, longest 19; every other
cell's longest is 6 or less.

| line | value for `I1` | ended streaks over it |
| --- | --- | --- |
| main: `2 × largest − median` | 70 | 0 |
| flow today (`calls = 40`) | 40 | 0 (and the 5 cut) |
| `2 × P95 − median` | 18 | 16 (1.4%) |
| 99th percentile | 20 | 9 |

The earlier note of this file counted every run that dealt with nothing, asked for calls or not, and gave 1,228 streaks
and a line of 19; the walk's count above replaces it.

## Cost of a round (millionths of a dollar, rounds whose cost is known), by cell

Query: `spent` joined to `started` by (work, run); per cell the median, the largest, the value after setting aside the
top `ceil(n / 20)`, and the count of rounds over each line.

| cell | rounds | median | largest | main line | rounds over it | `2 × P95 − median` | rounds over it | rounds over the 99th percentile |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| I1 | 5,459 | 188,692 | 80,259,436 | 160,330,180 | 0 | 3,782,780 | 132 | 54 |
| R1 | 1,749 | 169,339 | 37,747,233 | 75,325,127 | 0 | 1,968,601 | 49 | 17 |
| P1 | 1,043 | 213,298 | 5,670,975 | 11,128,652 | 0 | 3,065,752 | 15 | 10 |
| T2 | 1,012 | 73,840 | 2,158,596 | 4,243,351 | 0 | 1,006,095 | 14 | 10 |

The context a round adds (`measured.added`) gives the same picture: for `I1` (5,360 rounds) the main line is 2,045,842
and flags 0, `2 × P95 − median` is 145,362 and flags 110 (2.1%).

## Reading

On this history the main line flags no round of any cell, in cost or in context added, because the largest value, one
round of 80 million for a median of 0.19 million, puts the line past everything else. `2 × P95 − median` flags
about 1% to 2.5% of a cell's rounds and 1.3% of `I1`'s streaks; neither criterion rejects it. The one-in-twenty bound
of a line at the 95th percentile alone is not reached by it, since the doubling past the median takes it past the
95th percentile. This is a measurement of the line on the recorded history on one day, not of what a stop at it would
cost the owner in waits.

## What a stop by a line would do elsewhere

The same formula is used by two things that stop work.

- The time one test of the CI may run before it is stopped (`test_time` in `crates/driver/src/timed.rs`) pools every
  passed test of the latest 19 merged checks: on the latest 19 full runs of `ci.yml` (ordered by work number, which is
  a proxy for time) that is 81,317 values with median 20 ms, 95th percentile 428 ms and largest 102,260 ms. The line of
  main is 204,500 ms and stops no test; `2 × P95 − median` is 836 ms and would stop 2,257 tests, 2.8% of them, in
  those 19 checks: it fits a pool of different tests badly, since the tests that are long are not faults. Taking, as the
  value of each merged check, its slowest passed test gives 19 values (11,539 to 102,260 ms; median 71,833; largest
  after setting aside the top one 96,727) and a line of `2 × 96,727 − 71,833 = 121,621` ms, above every value of the 19
  checks but the largest, which is 102,260.
- The run guard stops a round whose context grew past the lines of `added` and `rate` at once. On cells with at least
  19 rounds, rounds past both lines: main's lines 0 of 11,800 rounds, `2 × P95 − median` lines 1 (cell `R1`). The guard's
  other signal, the jump of a first prompt against the session's last, is not measured here.

These are measurements of lines worked out once over the whole history on 2026-11-30, not of what each day's line would
have done.
