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

## Runs in a row that ask for calls and deal with nothing (a streak is a count of such runs between two runs that deal with something)

Query: finished runs per (work, cell) in order of `finished.at`, a group number that increases at each run whose
`dealt_with` is not `[]`, and the length of each group of runs whose `dealt_with` is `[]`.

Cell `I1`: 1,228 streaks; length 1 in 608, 2 in 211, 3 in 129, the longest 52 (5 streaks of 40 or more, 16 of 20 or
more, 66 of 10 or more). Other cells: `R1` 262 streaks, longest 19; `T4` 232, longest 10; `D1` 45, longest 18; every other
cell's longest is 6 or less.

| line | value for `I1` | streaks over it |
| --- | --- | --- |
| main: `2 × largest − median` | 103 | 0 |
| flow today (`calls = 40`) | 40 | 5 |
| `2 × P95 − median` | 19 | 16 |
| 99th percentile | 24 | 10 |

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
