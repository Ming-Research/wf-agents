# What the history of one more round costs, read whole and through the tally

For: decision `a-rounds-history-is-worked-out-once-as-it-ends` and whoever changes how the driver works out what a
work's rounds come to (`crates/driver/src/history.rs`, `Tally`).
Kept: until that working out changes again, git keeping it.

## What was expected, before any time was read

The plan of the change said, before the reading: what the driver works out of a work's rounds after each step, read
whole, grows near the cube of the rounds (the loop of `samples_read` runs `last_prompt_by` for each round, which reads
every round again, each time counting the run's rounds over again); read through the tally, it stays flat as the rounds
grow. No numbers were set as criteria before the reading.

## How it was read

The test `round-history-kept-measured/one_more_round.rs`, put into the tests of the driver's history as its first lines
say, on the change at 4fc135e78, read in one run of the fast CI on the runner 14900k (run 47777585774 of `fast.yml`), in
the test profile, which does not optimise the project's own crates: each time is an upper bound, and the ratios are the
result. It is kept beside this note, and in no commit of the code.

The work: the given number of runs, each of one round of the line `engineer`, the cells `build` and `plan` in turn, each
round with a try, its measures, its spend and a return, and a keep-warm ping of the line every tenth run. Then one more
run of one round is added. Read:

- whole: `samples_read`, `act_rounds_read`, `totals` and `has_unpriced` on the work with the round added, what the
  driver worked out after each step before the change;
- kept: `Tally::catch_up` on a copy of a tally caught up before the round was added, which then reads the round alone.

Each time is the median of the repeats in brackets, in milliseconds.

| rounds | whole | kept | whole / kept |
|---|---|---|---|
| 50 | 3.495 (7) | 0.0083 (7) | 421 |
| 100 | 17.479 (7) | 0.0080 (7) | 2,192 |
| 200 | 97.737 (3) | 0.0124 (7) | 7,898 |
| 400 | 596.173 (3) | 0.0111 (7) | 53,933 |

## What it says

- The whole reading took 6.1 times as long at 400 rounds as at 200, and 5.6 times from 100 to 200: faster than the
  square of the rounds (4), short of their cube (8).
- The tally took 1.3 times as long at 400 rounds as at 50, and less at 100 than at 50: it does not grow with the rounds.

The largest work of today had 402 rounds in 2.1 days (`research/deciding-on-growing-records-measured.md`, question 5).
At 400 rounds the whole reading took 0.6 s in this profile, at every step of the work; a work that never ends passes
that and keeps growing.
