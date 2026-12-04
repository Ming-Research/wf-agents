# What the line of a step's history says of nightly readings: a simulation of the rule

Written on 3 December 2026 for #635, before the simulation was run. The section "What the simulation gave" is added
after the run and changes nothing above it.

Whom it serves: the plan of #635, which has the engine judge each nightly reading of the whole rebuild by the rule that
judges a fast request's steps (decision `the-seconds-of-each-step-of-a-fast-run-are-judged-by-the-history-of-the-same-step-and-unit`,
`steps_slower` in `crates/driver/src/timed.rs`). It is removed with the plan's choice made, or kept where a decision
cites it.

## The question

The nightly measurement gives one reading per commit of main, with no median of several runs. Under the rule as it is
on main at 175b5bc33:

1. How often does a step with no change in it get said as slower, at a given swing of one reading?
2. How large a jump at one commit, which stays, is said, and how soon?
3. Is a steady growth over many commits said: from the start of the history, and after a flat stretch?

## How it is computed

`research/step-line-on-nightly-readings.py` computes the rule's arithmetic on made-up series. It is no measurement of the
system. It copies `history::line` (the largest value left once the top `ceil(n / 20)` are set aside, `2 × x − median`),
`HISTORY_SAMPLES` = 19, `STEP_RUN_OF` = 2, the run taken back over the groups right before it that are past the same line,
and the line given from the groups before that run. Each group is one reading. A series has 200 readings, the history the
rule keeps (`STEP_HISTORY`), so none is cut. A reading is the level times `1 + e`, with `e` drawn from a normal
distribution of standard deviation `s` (the swing of one reading), seeded so that the run can be repeated. The rule is
asked after each reading, as the engine asks it after each run it keeps, and the first reading after which it says the
step is slower is taken.

The series:

- flat: the level stays 1;
- a jump: the level is 1 to the 100th reading, then `1 + d` and stays;
- growth from the start: the level grows by `g` at each reading;
- growth after a flat stretch: the level is 1 to the 100th reading, then grows by `g` at each.

`s` is 0.01 and 0.02; `d` is 0.02, 0.03, 0.05 and 0.10; `g` is 0.002, 0.006 and 0.02. Each series is made 200 times.

What is expected, before the run, from the arithmetic: a flat series is said in a few of a hundred; a jump is said where
it is several times `s`; growth from the start is never said, since the history grows with it and the line, at twice the
distance from the median to the high end, stays above the newest reading; growth after a flat stretch is said once it has
risen past the flat stretch's line, unless the history has taken it in first.

This is exploratory: it shows the rule's behaviour, and no proposal is accepted or rejected by it.

## What the simulation gave

Run on 3 December 2026 with the script as committed beside this file (seed 635, 200 series of 200 readings each), in
1.6 s. "Said at it" counts series said slower from the jump's commit or one of the two after it; "readings after" is how
many readings after the change the rule first said it, at the median; "from" is the reading it said the step slower from,
at the median.

| Swing of one reading | Series | Said | Readings after | From |
|---|---|---|---|---|
| 0.01 | flat | 2 of 200 | - | - |
| 0.01 | jump of 0.02 | 17 at it (35 at all) | 2 | - |
| 0.01 | jump of 0.03 | 80 at it (105 at all) | 2 | - |
| 0.01 | jump of 0.05 | 192 at it (198 at all) | 2 | - |
| 0.01 | jump of 0.10 | 197 at it (200 at all) | 2 | - |
| 0.01 | growth of 0.002 from the start (1.49 times at the end) | 46 | 26 | 24 |
| 0.01 | growth of 0.006 from the start (3.29 times) | 6 | 23 | 21 |
| 0.01 | growth of 0.02 from the start (51 times) | 0 | - | - |
| 0.01 | growth of 0.002 after 100 flat (1.22 times) | 103 | 18 | 116 |
| 0.01 | growth of 0.006 after 100 flat (1.81 times) | 200 | 8 | 106 |
| 0.01 | growth of 0.02 after 100 flat (7.10 times) | 200 | 4 | 102 |
| 0.02 | flat | 6 of 200 | - | - |
| 0.02 | jump of 0.02 | 0 at it (5 at all) | - | - |
| 0.02 | jump of 0.03 | 2 at it (6 at all) | 3 | - |
| 0.02 | jump of 0.05 | 39 at it (55 at all) | 3 | - |
| 0.02 | jump of 0.10 | 193 at it (200 at all) | 2 | - |
| 0.02 | growth of 0.002 from the start | 37 | 29 | 27 |
| 0.02 | growth of 0.006 from the start | 29 | 24 | 22 |
| 0.02 | growth of 0.02 from the start | 2 | 23 | 21 |
| 0.02 | growth of 0.002 after 100 flat | 39 | 28 | 126 |
| 0.02 | growth of 0.006 after 100 flat | 171 | 14 | 112 |
| 0.02 | growth of 0.02 after 100 flat | 200 | 6 | 104 |

What it shows:

- A step with no change is said in 1 in 100 series of 200 readings at a swing of 0.01, and 3 in 100 at 0.02. With some
  80 steps in a reading of the whole rebuild, that is about one or two observations of nothing in 200 commits.
- A jump that stays is said, at the commit that made it and two readings later, where it is about five times the swing:
  0.05 at a swing of 0.01 (96 in 100), 0.10 at 0.02 (97 in 100). At three times the swing it is said in fewer than half.
- A growth that begins after a flat stretch is said once, from about where it began, once it has risen by some four to
  five times the swing: at 0.006 a reading and a swing of 0.01, every series, 8 readings after it began.
- A growth that runs from the start of the history is not said as it goes on: the few series that are said, are said in
  the first 30 readings, while the history is short, and of the steepest growth none is. The line, drawn from a history
  that grows too, stays above the newest reading. A growth the history already holds is what the history calls usual.

The expectation written above held, but for one part: growth from the start was said in up to 46 of 200 series, all in
the first 30 readings, where the expectation said never. The swing of one reading under the gate is not known until the third
measurement in `research/whole-rebuild-per-merge-measured.md` is made; what it gives places the nightly measurement in one
of the two halves of the table.
