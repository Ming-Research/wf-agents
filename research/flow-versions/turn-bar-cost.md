# What drawing a work's time bar takes once the bar reads the turn as the walk does, measured on 2026-11-29

Research for item #593 (W593). It serves the choice of how the bar reads a run at rest that the turn of its project keeps
from beginning its next round, and is kept until the way the bar reads the turn changes again.

## Question

Before the change the bar of a work read the turn from the stretches in which the other works of the project held it, and
judged for itself whether the turn kept a run at rest from beginning a round (`!room.turn && takes_turn`, no reading of the
work). Now it builds the room of each place as the walk does, from the stretches every work of the project held or wanted
the turn, and for a run at rest asks the engine what holds it back ([`engine::held`]), as the page does, so that the three
read the turn once. Does drawing the bar of a work cost more than it did, at the size of the largest works?

## How it is measured

A test of `crates/driver/src/time.rs`, kept for the runs and not merged, builds a work on the small test flow whose writer
takes the turn and whose round fails `n` times, the owner letting it on a second after each failure, so that the work has
`n` waits and one run of `n` rounds. For `n` = 20, 100 and 200 it draws the bar nine times with `stretches_to`, which
decides each wait with `Waits::at` as the bar of a work going on does and draws what is kept as a work ends, up to the
time the work ends, and reports the median, the lowest and the highest. Two loads:

- no turns: no other work in the project;
- turns: two other works hold the turn one after the other for three seconds each, and the work wants it from the start,
  so that each of its `n` waits is a wait for the turn of a run at rest, which is the dearest path.

Each run first times three times a fixed loop of 100 million integer operations, so that the machines the runs landed on
can be told apart. They run in CI, which builds the project's own crates unoptimized, so the times overstate what the
installed engine takes; the codes are built alike. No criterion was written before the first run: the numbers are
exploratory.

The codes are main at 92166ca38, with the test added (before); the branch with a copy of the work made at each decision
that asks the engine (after, first); and the branch with one copy made for a draw, which has the records of each place
put into it (after).

## Results

Medians, no turns / turns, with the loop's three times as the calibration.

| run | code | calibration | n = 20 | n = 100 | n = 200 |
|---|---|---|---|---|---|
| 46309878862 | before | 0.23, 0.26, 0.24 s | 166 / 175 µs | 2.26 / 2.39 ms | 9.69 / 11.47 ms |
| 46311632636 | before | 0.25, 0.25, 0.30 s | 218 / 174 µs | 2.24 / 2.51 ms | 8.61 / 8.97 ms |
| 46311634080 | before | 0.23, 0.23, 0.29 s | 302 / 319 µs | 3.48 / 3.52 ms | 12.22 / 12.72 ms |
| 46309887243 | after, first | 0.44, 0.54, 0.32 s | 172 / 402 µs | 2.29 / 5.99 ms | 8.22 / 23.98 ms |
| 46309882777 | after, first | 0.31, 0.31, 0.27 s | 349 / 807 µs | 3.67 / 9.71 ms | 12.34 / 24.72 ms |
| 46311640755 | after | 0.22, 0.22, 0.22 s | 172 / 320 µs | 2.22 / 4.35 ms | 8.68 / 17.58 ms |
| 46311638789 | after | 0.52, 0.29, 0.31 s | 175 / 327 µs | 2.27 / 4.54 ms | 8.90 / 17.97 ms |

A fourth run of the code before (46309874865) landed on a machine whose loop took 1.4 to 2.2 s and whose draws spread from
7 to 91 ms, and is left out.

What is read from them, by the ratio of turns to no turns inside one run, which does not depend on the machine:

- With no turns the draws of the code before and after are the same to within the spread between runs of one code (at
  `n` = 200, 8.6 to 12.2 ms before and 8.2 to 12.3 ms after).
- With turns the code before draws 1.0 to 1.2 times what it draws with none (one reading of 0.8, at `n` = 20, whose draw
  with none spread from 177 to 489 µs); the first code after, 2.0 to 2.9 times; the code after, 1.85 to 2.03 times. Each
  wait for the turn of a run at rest costs 0 to 9 µs more than a wait that is none before, 11 to 79 µs after in the first
  code, and 7 to 45 µs in the code after (7 µs at `n` = 20, 21 to 23 µs at 100, 44 to 45 µs at 200).
- The cost grows with the size of the work, as the engine reads the records of the work for each such wait. The test builds
  one run of `n` failed rounds, in which the engine reads each round's waits among the records of the run, so it is the
  dearest shape; a work of the same size in many short runs was not measured.
- The stretches kept as a work ends draw once: 9 ms more at `n` = 200, all of whose waits are waits for the turn.
- The bar of a work going on decides at the middles of at most 96 cells ([`a-live-bar-asks-at-its-cells-middles`]), so a
  request costs at most 96 such decisions: 96 times 45 µs, about 4 ms, where the code before took under 1 ms. This is
  computed from the figures above and was not measured on the live bar.
- Copying a work with its records replaced ([`Work::on_records`]) for the largest work of the store (280 rounds, 669
  blocks of content, each assumed to be 4 KiB) took 147 and 338 µs in the two runs of the first code after (46309887243,
  46309882777).
