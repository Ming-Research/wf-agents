# A measurement's rounds set by its data: the questions, and how each is judged

Written on 4 December 2026 for #710, before anything was computed, simulated or measured. #710 makes the engine run a
measurement in slices, work out an interval for each comparison, stop each piece once it is told apart or known to the
resolution, and stop the whole measurement where it would pass its `too_long`. This note holds the questions, the
comparison that answers each either way and the result that rejects each proposal. What was found is added below the
line "What was found", and nothing above it is changed afterwards.

## Words

- A round runs each side once. A side is one of the things compared, such as `base`, `twin` and `candidate`; one side is
  the reference, and the twin is a second copy of the reference.
- A piece is one thing a round measures, such as one test at one depth. A metric is one number a piece gives, such as
  seconds.
- A comparison is one piece, one metric and one side that is not the reference. Its values are the ratios, round by
  round, of the side's number over the reference's.
- The interval of a comparison is the distribution-free interval of at least 95 in a hundred for the median of its
  ratios: the order statistics of rank `k` and `n + 1 - k` of the `n` ratios, `k` the largest rank for which the two
  tails of a binomial of `n` trials at one half, below `k`, hold at most 5 in a hundred.
- The resolution of a metric is the smallest difference its measurement must tell, as a part of the reference's value.

## What the research could and could not read

- The engine's records hold no run of a measurement and no turn on a machine (`timed` has no row of `measure.yml`, and
  `machine_holds` is empty; read by `query` on 4 December 2026). So nothing kept says how long `rust-build` takes or
  how far its twin swings.
- The rows of each round of Whitefoot's `compiler-compare` and of Firn's `redis-bench` are in the artifacts of their
  runs on GitHub. An agent cannot read GitHub. The checkouts of both projects on this machine hold only the tables their
  records copied: medians and intervals, no round. Whitefoot's own record says its rounds of `compiler-compare` on the
  build machine are no evidence, since every reading fell on a grid of 0.1 s
  (`research/experiments/interpreter-compare/RESULTS.md` of Whitefoot). Firn's runs hold 2 to 6 passes a cell, and an
  interval needs 6.
- The owner decided on 4 December 2026 that no measurement runs on the build machine without the owner's yes. So
  questions 5 to 7 below are written here and measured only after that yes.

So questions 1 to 3 are answered by exact computation and by simulated rounds, whose noise is set to span what the
records give: the twin of `rust-build` differed from its base by 0.03 to 0.6 in a hundred of the median
(`research/carry-lower-crate-measured.md`), a hosted run of Whitefoot's read twin half-widths of 0.33 to 2.98 in a
hundred against resolutions of 2 and 3, and Firn counts a pass whose twin is within 3 in a hundred. In units of the
resolution, the spread of one round's ratio lies between about 0.1 and 2. A simulation shows what a rule does under
the noise it is given. It does not show what noise the machines have: questions 5 to 7 and the first runs of Firn's and
Whitefoot's measurements under the new contract do.

## Question 1. Is the interval's rank right?

The comparison: the rank the script works out for each `n`, against a published table that was not made from the
script: Table A-7, "Critical Values for the Sign Test", of Triola's Elementary Statistics (9th edition, Pearson 2004),
column 0.05 in two tails, `n` from 1 to 25. The table gives the largest count of the less frequent sign that rejects;
the rank is that count plus one, and `*` in the table is no interval. For `n` of 30, 40 and 50 the comparison is the
cumulative binomial table of J. Hanley's notes on the sign test (McGill, 2001): the largest count whose entry is at
most 0.025.

Rejected: if the rank differs from the table's for any `n`.

## Question 2. What does looking after every slice do to the stop rule?

The item's rule for one comparison, at each look: the interval wholly on one side of 1 stops it as changed; wholly
within the resolution stops it as not different to the resolution; the twin's interval not holding 1 stops it with no
conclusion; otherwise it takes more rounds. Each interval is right 95 times in a hundred at one look. A rule that
looks again after every slice stops at the first look that passes, so its errors add up over the looks.

The comparison, on simulated rounds with no change and no bias, and with a change of twice the resolution, at a spread
of one round's ratio of 0.1, 0.25, 0.5, 1 and 2 times the resolution, a first slice of 6 rounds and a limit of 96:

- the looks: after every 6 rounds, against after 6, 12, 24, 48 and 96;
- the twin: (T0) not holding 1 at a look stops the comparison with no conclusion, as the item says; against (T2) not
  holding 1 at a look gives no verdict at that look and one more slice, and stops with no conclusion only where it does
  not hold 1 at the next look either.

The noise is drawn three ways: normal; normal with one run in ten disturbed to five times the spread; and normal with a
part that wanders from round to round (each round keeps 0.7 of the last round's wander), which no order of the sides
takes out.

Measured for each: the share of comparisons with no change that stop as changed; the share with no bias that stop with
no conclusion; the share with a change of twice the resolution that stop as changed; and the rounds to the stop.

Rejected:

- Looking after every 6 rounds is rejected if, with no change and normal noise, more than 10 in a hundred comparisons
  stop as changed at any spread: twice what one look allows. The looks at 6, 12, 24, 48 and 96 are then taken if they
  stay under it.
- T0 is rejected if, with no bias and normal noise, it stops more than 5 in a hundred comparisons with no conclusion at
  any spread. T2 is then taken if it stays under 5 and still stops at least 90 in a hundred comparisons whose twin is
  biased by twice the resolution at a spread of 0.5.

## Question 3. With many pieces and metrics, at what level does each comparison stop?

Firn's default comparison has 36 pieces with two metrics each, so 72 comparisons of the candidate and 72 of the twin.
At 95 in a hundred each, some stop as changed by chance in every run.

The comparison, on the same simulated rounds: (M0) each comparison at 95 in a hundred, the result saying how many of
the run's comparisons stopped as changed, how many of the twin's did, and how many chance alone gives; against (M1)
each comparison at a level that keeps the chance of any false change in 72 at 5 in a hundred (1 - 0.05/72), whose
first interval needs 12 rounds.

Measured: the rounds to the stop of a comparison with no change, at each spread, under each.

Rejected: M1 is rejected if it raises the rounds to the stop, summed over the five spreads, by more than half. The
owner's ceiling for a measurement is an hour, and M0 tells the reader the same thing, how many changes chance gives, at
no round.

## Question 4. How far off is the estimate of the rounds still needed?

After the first slice the engine estimates, for each comparison not yet stopped, the rounds it needs, and stops the
measurement at once where the time for them passes `too_long`. Two estimates are compared on simulated comparisons that
did not stop at the first look, at spreads of 0.5, 1 and 2 times the resolution, with no change and with a change of
half the resolution, the worst place for it:

- (E1) the interval narrows as one over the square root of the rounds: `n * (h / t)^2`, `h` the interval's half-width
  after `n` rounds and `t` the half-width at which it would stop, the larger of the centre's distance from 1 and the
  resolution less that distance;
- (E2) the spread of the ratios is estimated from the first slice (their median distance from their median, times
  1.4826), and the half-width after `N` rounds is that spread times the normal quantile of the interval's rank at `N`;
  the estimate is the first look at which that half-width is at most `t`.

Measured: the rounds at which the comparison really stopped (looking every 6 rounds, to a limit of 600), over the rounds
estimated: its median and the span from the 5th to the 95th value in a hundred.

Rejected: an estimate is rejected for stopping a measurement early if the true rounds are under half the estimate for
more than 5 in a hundred comparisons: it would stop measurements that had time to finish. The narrower span is taken.
If both are rejected, the engine stops early only where the estimate is over the limit by the factor the 5th value
gives, and says the estimate and that factor in the result.

## Questions 5 to 7 need the build machine, and the owner's yes

Asked of the owner before any run. Each is one request of `rust-build` as main has it: 5 pairs of base, twin and
candidate under the machine's gate, about 13 minutes of its job by the earlier runs (695 to 810 s,
`research/carry-lower-crate-measured.md`). The candidate is this work's branch at a commit that changes no Rust file,
so the candidate is a second twin: every difference is noise.

5. **What a slice costs beyond its rounds.** Measured: the job's time less the sum of the rows `wall` (the time spent
   timing), and what the steps before the timing took, from the job's log lines. The comparison: that fixed part
   against the time of 6 rounds. If the fixed part is more than half of 6 rounds' time, a later slice must not build
   each side again from nothing, and the contract says how a workflow keeps what it built between the slices of one
   request; if it is less, each slice may build again and the contract says nothing of it.
6. **The resolution of `rust-build`.** Measured: for `whole-total` and `request-total`, the 15 ratios of twin over base
   and candidate over base of three runs, and the half-width of the interval of each after 6, 12 and 15 rounds. The
   resolution is the smallest of 0.5, 1 and 2 in a hundred that the interval of every one of the four comparisons is
   within after the first 6 rounds. Rejected: a resolution the interval of 6 rounds is not within is not declared, since
   every request would then take a second slice.
7. **Whether rounds of different slices may be put together.** Each run builds every side again, so a run may shift a
   ratio as a whole. Measured: the median ratio of twin over base of each of the three runs, for the two pieces.
   Rejected: putting the rounds of several slices into one interval is rejected if a run's median lies outside the
   interval of the other two runs' ten ratios for either piece; the contract then keeps each side's build across the
   slices of a request, so that the slices measure the same builds.

The first run answers 5 alone and is asked for first. The other two are asked for only if the first shows nothing that
changes the plan.

## What was found

Computed on 4 December 2026 with `research/measurement-rounds-by-data.py`, on one processor of the machine the agents
run on, each command within 20 seconds. Two sentences above the line named the questions that need the build machine as
4 to 6; they are 5 to 7 and say so now. Nothing else above the line was changed.

### Question 1: the rank is the published tables' (`ranks`)

For every `n` from 1 to 25 the rank is the count of Triola's table plus one, and no interval where the table prints
`*`; for 30, 40 and 50 it is Hanley's (10, 14 and 18). None of the 28 differs. Run with a level of 90 in a hundred in
place of 95, the same check says 15 differ, so it does tell a wrong rank. The first interval is at 6 rounds, the least
and the greatest of the six.

### Question 2: looks at 6, 12, 24, 48 and 96, and one more slice before a twin ends a comparison (`looks`)

4,000 comparisons each. The share with no change that stops as changed, in a hundred, and the mean rounds to the stop:

| Noise | Spread | Looks every 6 | Rounds | Looks at 6, 12, 24, ... | Rounds |
|---|---|---|---|---|---|
| normal | 0.1 | 3.2 | 6.0 | 3.2 | 6.0 |
| normal | 0.25 | 3.2 | 6.0 | 3.2 | 6.0 |
| normal | 0.5 | 4.0 | 7.5 | 4.0 | 7.5 |
| normal | 1 | 7.5 | 16.1 | 7.2 | 19.5 |
| normal | 2 | 13.8 | 45.5 | 9.8 | 67.3 |
| disturbed | 0.1 | 2.8 | 6.1 | 2.8 | 6.1 |
| disturbed | 0.25 | 3.5 | 7.6 | 3.6 | 7.6 |
| disturbed | 0.5 | 4.8 | 10.2 | 5.0 | 10.6 |
| disturbed | 1 | 8.2 | 21.1 | 7.7 | 28.1 |
| disturbed | 2 | 15.6 | 56.8 | 10.6 | 77.3 |
| wandering | 0.1 | 10.0 | 6.0 | 10.0 | 6.0 |
| wandering | 0.25 | 10.2 | 6.1 | 10.2 | 6.1 |
| wandering | 0.5 | 18.1 | 9.6 | 17.2 | 10.2 |
| wandering | 1 | 35.0 | 23.0 | 32.5 | 32.9 |
| wandering | 2 | 51.9 | 50.7 | 41.0 | 66.6 |

- Looking after every 6 rounds is rejected: with normal noise at a spread of 2 resolutions, 13.8 in a hundred
  comparisons with no change stop as changed, over the 10 written. The looks at 6, 12, 24, 48 and 96 stay under it
  (9.8, which 4,000 comparisons give to within about 1) and are taken. They cost rounds where the noise is large: 19.5
  against 16.1 at a spread of 1, since a comparison that would stop at 18 runs to 24.
- A real change of twice the resolution stops as changed in every comparison at every spread, after 6 rounds up to a
  spread of 0.5, 6.8 at 1 and 12.7 (every 6) or 14.8 (doubling) at 2.
- Where the ratio wanders from round to round, 10 to 52 in a hundred comparisons with no change stop as changed
  under either looks. The interval takes each round as a fresh draw, and no rule of looks mends rounds that are not.
  Whether real rounds wander is question 7's to show; the twin wanders with the candidate where the wander is the
  base's, and then stops the comparison.

The share with no change and no bias that stops with no conclusion, in a hundred (normal noise):

| Spread | T0, looks every 6 | T0, looks doubling | T2, looks every 6 | T2, looks doubling |
|---|---|---|---|---|
| 0.1 | 3.0 | 3.0 | 1.1 | 1.1 |
| 0.25 | 3.0 | 3.0 | 1.1 | 1.1 |
| 0.5 | 3.7 | 3.7 | 1.4 | 1.4 |
| 1 | 7.1 | 7.3 | 2.9 | 2.2 |
| 2 | 12.3 | 9.8 | 6.2 | 2.3 |

- T0, the item's rule, is rejected: it ends 7.1 to 12.3 in a hundred comparisons with no conclusion at spreads of 1
  and 2, over the 5 written, and 3.0 at the smallest spread, where it costs a piece its conclusion for six ratios that
  fell on one side by chance.
- T2 with the doubling looks stays under 5 at every spread (1.1 to 2.3) and ends every comparison whose twin is biased
  by twice the resolution at a spread of 0.5 (100 in a hundred; 96 at a spread of 2). It is taken: a twin that does not
  hold 1 gives no verdict at that look, and ends the piece with no conclusion where it does not hold 1 at the next look
  either. Its rounds with no bias are 6.2 against 6.0 at the small spreads.
- Not judged, since no criterion was written for it: a twin biased by 0.2 of the resolution ends 87 in a hundred
  comparisons with no conclusion at a spread of 0.1 under either rule, and 20 to 23 at 0.25. A measurement far more
  exact than its resolution asks would lose pieces to a bias far under that resolution. Question 8 below asks whether
  `rust-build` is one.

### Question 3: each comparison at 95 in a hundred (`levels`)

One level for 72 comparisons is 0.99931, and its first interval needs 12 rounds. With no change, the rounds to the
stop are 12.0, 12.0, 15.3, 36.4 and 89.7 at the five spreads, against 6.0, 6.0, 7.5, 16.1 and 45.5 at 95 in a hundred:
165.4 against 81.1 summed, 2.04 times. M1 is rejected, over the half written. M0 is taken: each comparison at 95 in a
hundred, and the result says how many comparisons of the candidate stopped as changed, how many of the twin did, and
how many chance gives (3.2 to 9.8 in a hundred of the comparisons with no change, by the table above; 3.1 at the first
look, which is two tails of six ratios on one side).

### Question 4: the estimate is rough, and stops a piece early only by a factor (`estimate`)

1,500 comparisons each that had not stopped where the estimate was made. The true rounds over the estimate, after the
first slice, looking every 6 rounds:

| Spread | Change | E1: median, 5th, 95th | E1 under half | E2: median, 5th, 95th | E2 under half |
|---|---|---|---|---|---|
| 0.5 | 0 | 1.41, 0.65, 1.95 | 1.7 | 2.00, 0.67, 2.00 | 0.7 |
| 0.5 | 0.5 | 1.38, 0.63, 2.18 | 1.8 | 1.50, 0.67, 3.00 | 1.0 |
| 1 | 0 | 0.96, 0.28, 2.54 | 19.7 | 1.00, 0.40, 3.00 | 9.4 |
| 1 | 0.5 | 1.14, 0.29, 3.47 | 16.1 | 1.50, 0.40, 5.00 | 6.8 |
| 2 | 0 | 0.93, 0.19, 4.43 | 26.4 | 1.50, 0.32, 7.50 | 12.1 |
| 2 | 0.5 | 0.99, 0.17, 5.37 | 26.1 | 1.57, 0.29, 8.00 | 12.7 |

Both are rejected for stopping a measurement early on the estimate alone: at spreads of 1 and 2 the true rounds are
under half the estimate for 6.8 to 26.4 in a hundred comparisons. Six ratios say little of a spread. The spans are
about as wide (the 95th value over the 5th is 3 to 32 for E1 and 3 to 28 for E2), and E2's 5th value is the higher in
every row, so E2 is taken.

So the engine stops a piece early only by a factor, as written. Added after this result, to find the factor for the
looks question 2 took: the same measure with the estimate made at each look of 6, 12, 24, ... (the second table the
command prints). E2's 5th value is 0.40 to 0.67 at 6 rounds, 0.44 to 0.80 at 12 and 0.53 to 1.14 at 24; E1's is 0.23
to 0.65, 0.37 to 1.12 and 0.37 to 0.87. The factor is 0.4, the least 5th value of E2: a piece is stopped early where 0.4
of its estimate is more rounds than the limit leaves, which is an estimate over 2.5 times what fits. At most 5 in a
hundred pieces so stopped would have finished in time, under the noise simulated. A piece whose estimate is between
1 and 2.5 times what fits runs on, and stops at the last look that fits with its interval as narrow as it got.

### Question 8, added after the simulation and before any run: does the twin of `rust-build` hold 1?

The simulation showed that the twin's rule ends most comparisons with no conclusion where the twin is biased by a
small part of the resolution and the noise is smaller still. Measured in the three runs of question 6: for
`whole-total` and `request-total`, whether the interval of twin over base, and of candidate over base, which is a twin
too in these runs, holds 1 after 6, 12 and 15 rounds. Rejected: the rule that a twin not holding 1 ends the piece with
no conclusion is rejected for `rust-build` if any of the four intervals does not hold 1 after 12 rounds and after 15
both; the twin is then judged against the resolution instead (a twin whose interval lies within the resolution is
sound, and one that reaches beyond it and does not hold 1 ends the piece), and the plan says so before it is built.

### Questions 5 and 7, amended on 4 December 2026, before any run

Two of the rules written above for the runs on the build machine were found wrong before anything ran, and are
replaced here. The text above the line stands as it was written.

- **Question 7.** The rule written, a run's median outside the interval of the other two runs' ten ratios, rejects by
  chance: on 20,000 simulated sets of three runs and two pieces with no shift at all, one such median lies outside
  15.4 times in a hundred, and at least one of the six does 63.5 times in a hundred. It is replaced by a rule on the
  size that matters: putting the rounds of several slices into one interval is rejected if, for either piece, the
  medians of twin over base of the three runs differ from each other by more than half the resolution question 6
  gives. A shift under that is under what the measurement is asked to tell.
- **Question 5.** The rule written, a fixed part over half of 6 rounds' time, takes no account of how often a second
  slice runs. It is replaced: a later slice keeps what the first built only if the fixed part is over half of 6
  rounds' time and question 6 finds that a comparison of `rust-build` with no change is not within its resolution
  after the first 6 rounds, or if question 7 rejects. Where the first slice ends a measurement with no change, a
  second slice is the exception, and building again is paid only then.

### Questions 5, 6 and 8: the one run the owner allowed (5 December 2026)

The owner allowed one run, not three. It was one request of `rust-build` as main had it, with the request text of
scenario (i) of `research/carry-lower-crate-measured.md`, on this work's branch at b7c25f7d5, which changes no Rust
file against its base d8e20be8a: run 47504750183, whose one job took 850 s. Its file is kept whole as
`research/measurement-rounds-by-data/run-1.csv`, and `measurement-rounds-by-data.py rows` reads it (the file's own
median rows equal the medians of its runs, so no row was copied wrong). One run is 5 rounds, and an interval needs 6,
so nothing below is an interval.

**Question 5, what a slice costs beyond its rounds.** The 15 timed runs took 377.7 s by the clock, 75.5 s a round (a
run 22.5 s in the first pair and 25.8 s after it). The rest of the job, 472.3 s, is its fixed part: the checkouts, the
page and the two build directories of each of three sides from nothing, the wait at the gate, the upload. An agent
cannot read the job's log, so the parts of the 472 s are not known apart. Six rounds take 453 s, and half of that is
227 s: the fixed part is over it, about twice.

- More than half of a run of `rust-build` today, 472 of 850 s, is not timing.
- A first slice of 6 rounds comes to about 925 s, 15 minutes. Each further slice costs its rounds and 472 s more, so
  the looks at 6, 12 and 24 rounds come to about 3,230 s, under the hour `too_long` gives, and a look at 48 does not
  fit.
- By the amended rule, a later slice keeps what the first built only if, besides, a comparison with no change is not
  within its resolution after 6 rounds, or question 7 rejects. Neither can be said from 5 rounds. With the resolution
  below, a comparison with no change is expected to end in the first slice, so nothing is kept between slices in
  #710, and the first request of the built measurement says whether that holds.

**Question 6, the resolution.** The five ratios, as parts in a hundred off 1:

| Piece | Side over base | Pairs 1 to 5 | Least | Greatest | Spread of the five |
|---|---|---|---|---|---|
| `whole-total` | twin | -0.51, +0.27, -0.05, +0.71, -0.57 | -0.57 | +0.71 | 0.54 |
| `whole-total` | candidate | -0.10, +0.31, +0.24, -0.16, -1.04 | -1.04 | +0.31 | 0.54 |
| `request-total` | twin | +0.99, +0.17, -0.69, -0.04, +0.20 | -0.69 | +0.99 | 0.60 |
| `request-total` | candidate | +0.19, -0.02, -0.26, -0.31, +1.06 | -0.31 | +1.06 | 0.55 |

One round's ratio swings by about 0.55 in a hundred, far more than the 0.03 to 0.6 in a hundred between the medians
of five that the earlier records gave. The interval of 6 rounds is their least and greatest, so it holds the least and
greatest of these five. All four reach beyond 0.5, and two reach beyond 1 (-1.04 and +1.06): resolutions of 0.5 and 1
in a hundred are ruled out by this run, whatever a sixth round reads. All four lie within 1.1, so 2 in a hundred is
the resolution the rule gives, as far as five rounds can say; a sixth round would have to fall 3.6 spreads off to
break it. The number declared is 0.02, and the first request of the built measurement confirms it on 6 rounds. At
that resolution the spread is about 0.28 of the resolution, where the simulation ends a comparison with no change in
the first slice (6.0 to 7.5 rounds at spreads of 0.25 and 0.5).

**Question 7, rounds of several slices in one interval.** Not measured: it needs more than one run.

**Question 8, whether the twin holds 1.** No interval can be had from 5 rounds. Of the five ratios, 2, 2, 3 and 2 are
above 1 in the four comparisons, and every one of the four ranges holds 1: nothing here shows a side that is always
slower. The measurement is not far more exact than its resolution (a spread of 0.28 of it), which is where the
simulation found the twin's rule to cost pieces. The rule stands as question 2 took it.

**What is left for the first request of the built measurement**, which the owner is asked for again: the interval of
6 rounds against 2 in a hundred (question 6), the medians of two slices against each other (question 7), and the
twin's interval against 1 after 12 rounds (question 8). It can be asked only after #710 is merged and the engine runs
it: a measurement runs main's workflow file and main's declaration, never a work's own.

### Question 4, made plain on 5 December 2026: what the estimate is that the factor was measured for

A review of #710's plan found that the plan read the estimate as rounded up to a look of 6, 12, 24, ..., which the
script does not do. In both tables of question 4 the estimate is `e2`'s: the first count of rounds, in steps of 6 from
the rounds held, at which the half-width worked out is at most the target. Only the true rounds are a look. The factor
0.4 holds for that estimate. Rounded up to a look, the estimate would be up to twice as large, and 0.4 of it would
stop pieces whose estimate is only 1.25 times what fits. The plan now takes the estimate as the script computes it.

### How pieces end for time, worked out on 5 December 2026 (`order`)

The plan ended a piece early where 0.4 of its estimate is more rounds than the last look the time left allows, and did
not say for which pieces that look is worked out. A slice takes its fixed part and the round times of the pieces it
measures, so the last look depends on which pieces run on. Three rules are compared. Each first ends pieces `beyond`;
the first two then end every piece left `unresolved` where their next slice does not fit in the time left.

- **Largest first**, the rule first built: the pieces over the last look of those still measured end one at a time,
  the one that needs the most rounds first, and the look is worked out again without each.
- **Fewest first in two steps**: the pieces are taken in order of the rounds they need, the fewest first, and each
  goes on where 0.4 of its estimate is at most the last look of itself and the pieces before it that go on.
- **The one rule**: taken in the same order, a piece goes on only where a slice of itself and the pieces before it that
  go on fits in the time left and 0.4 of its estimate is at most their last look. One over the look ends `beyond`;
  one within it with no slice that fits ends `unresolved`. No step follows.

This is exact computation of a rule's property, with no chance in it. A rule is rejected if, in any case computed, a
piece that does not run the next slice would: a slice of it and the pieces that run fits in the time left, and 0.4 of
its estimate is within their last look. Such a piece ended for the time of a piece that ended too. The criterion was
written after a first computation showed largest first at fault, not before as the questions above were; and as first
written it stopped at the pieces that go on and left out the step that ends them where no slice fits, which a review
of the plan found. The numbers below are of the criterion as it stands here.

- **The worked cases.** 6 rounds held, 20 s a slice beside its rounds, 100 s left; `dear` takes 30 s a round and
  `cheap` 3 s, and `cheap` needs 48 rounds. The last look of both is 6 rounds, of `dear` alone 6 and of `cheap` alone
  24, and 0.4 of 48 is 19.2.
  - `dear` needs 30 rounds. Largest first ends `cheap` (19.2 over 6), then `dear` (12 over 6), and nothing runs.
    The other two end `dear`, and `cheap` runs on.
  - `dear` needs 12 rounds. In both two-step rules `dear` goes on (4.8 within 6), `cheap` ends for the look `dear`
    holds at 6, and then `dear` ends too, since its slice of 200 s does not fit: nothing runs. The one rule ends
    `dear` `unresolved`, and `cheap` runs on.
- **The grid.** Needs of 12, 30, 48, 72, 120 and 600 rounds, round times of 1, 3, 10 and 30 s, and 50, 100, 200, 400
  and 800 s left: 2,880 cases of two pieces and 69,120 of three.

| Rule | Two pieces | Three pieces |
|---|---|---|
| Largest first | 138 | 6,884 |
| Fewest first in two steps | 41 | 2,545 |
| The one rule | 0 | 0 |

The first two are rejected. The one rule ends no piece that either of them lets run, and gives other pieces than
fewest first in two steps in exactly the cases that rule fails. It cannot end a piece wrongly: a piece ends only where
no slice of itself and the pieces that go on before it fits, or it is over their look, and the pieces that go on after
it only make a slice harder to fit and the look shorter. A piece that goes on stays within the look and keeps a slice
that fits: one taken after it goes on only where a slice of them all fits and its own need, which is no smaller, is
within their look. The plan takes the one rule; pieces that need the same rounds are taken in the order of their
names. The rule is not claimed to keep the most pieces running.

### The twin's bias is a margin, 22 December 2026

This supersedes "The rule stands as question 2 took it" above, and rule T2 where a twin's bias is within the
resolution. A twin whose interval held no 1, however little it missed it, gave no verdict, so that a
measurement far more exact than it was asked to be could tell nothing: twins of -0.02 to -0.00 in a hundred against a
resolution of 1 left candidates 29 in a hundred lower without a conclusion (observation O4087).

The rule now: the margin `b` is 0 where the twin's interval holds 1, and otherwise the distance from 1 of its farther
end. Where the twin holds no 1 and reaches beyond `1 - r` to `1 + r`, there is no verdict, and `biased` at the second
look running, as before. Otherwise a comparison ends higher where its interval lies above `1 + b`, lower where below
`1 - b`, within where inside `1 - r + b` to `1 + r - b`, and else goes on. With `b` 0 this is the rule as it was.

The estimate takes no margin. It decides which pieces end for time, and its factor 0.4 was measured without one. The
margin is what one look's twin showed, which usually shrinks at the next, while a target near or under 0 estimates the
most rounds there are and ends the piece at once, with every metric of it. The cost: a comparison the margin alone holds
open goes on until its interval clears or its time ends, which can be the measurement's whole limit, where the second
look ended it before. Its estimate can then be no more than the rounds run, and the result gives no rounds and no time
still needed.

Not taken: the rule question 8 names, a twin within the resolution being sound and the normal verdicts applying. It
ends more comparisons, and it can report the machine's bias as a change, or hide a change behind it. The margin costs
the small changes a large bias leaves undecided. Nothing was simulated again: for a twin that holds 1 the rule is the
one simulated, and for one that holds none the margin only asks more of a verdict than the rule question 8 names.

