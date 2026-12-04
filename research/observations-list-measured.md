# What listing the observations costs, read whole and read for the ones shown

A record of one measurement, to say why `Observations::list` reads in two passes, a light one for every observation and
then the texts and the item titles of the ones it gives only (principle `measure-speed-and-cost`). It is evidence of
that choice and goes when the choice is next looked at; it states no requirement.

## What was measured, and how

The question: on a store of about 2,000 observations, is `Observations::list` with what `wf-agents observations` asks by
default (the observations not handled, at most 20) faster than `Observations::all`, which reads the text of every
observation? The proposal is rejected if its median is not below `all`'s.

One test seeds the store: a work with one return of two observations, each text 1,000 characters, whose rows (`started`,
`finished`, `back`, `moments`, `observations`) are copied under 964 more run numbers. That makes 1,930 observations, 1,930
of them kept by a run, from 965 distinct returns, none handled, none tagged. Of the real store (2,032 observations, 1,738
kept by a run, 965 returns) it keeps the number of returns and the size of the texts. Then each of three tests did this,
and each ran through `run_tests` three times on each of two commits, in the unoptimized build of the checks, on the
project's fast CI machine:

- `seed`: the seeding and one cheap read of the tags, to take off the other two.
- `all`: the seeding, then 20 reads through `Observations::all`.
- `list`: the seeding, then 20 reads through `Observations::list` with `limit` 20 and everything else its default.

The time of each is the test's time as the JUnit result gave it (`timed_tests.millis` of the work's records).

## What was read

| test | readings in milliseconds | median |
|---|---|---|
| `seed` | 39, 44, 44 | 44 |
| `all` | 243, 247, 248, 249, 250, 266 | 248.5 |
| `list` | 98, 101, 101, 102, 106, 118 | 101.5 |

The `all` and `list` rows each hold three readings on commit `a28ec05798a069d28a638f503f617c8f1bd1ccbe` and three on
`f36bf473ae0027da0a007ab7e95190f3a4eb4bd6`; the `seed` row holds the three of the second commit, where it was added. The
commits differ only by that added test.

Taking the seeding off and dividing by the 20 reads: a read through `all` takes about 10.2 ms, a read through `list`
about 2.9 ms, a third.

## What it says

- `list` is below `all` on this shape in every reading: the highest of its six, 118 ms, is under the lowest of `all`'s
  six, 243 ms. The proposal is not rejected.
- The read that is left in `list` is the light pass, which still goes over every observation (rows, tags, changes and the
  projects of the items); what it leaves out is decoding 965 returns and reading the titles of the items. How much of the
  2.9 ms is each was not measured.
- A fault in the text of a return that the list does not give no longer stops the list. The store tests hold that.

## Not measured

The installed engine's own time of `GET /api/v1/observations`: the figures above are of the store alone in the
unoptimized build of the checks, not of the engine's loop or of its answer's size, and no installed engine was read. How
the time grows with the number of observations (only one size was tried).

## The tests

The three one-off tests (`measured_seed_of_two_thousand_observations`, `measured_all_of_two_thousand_observations`,
`measured_list_of_two_thousand_observations`) and their seeding function were in `crates/store/tests/all/store/observations.rs`
on the two commits named above and were deleted in the work that holds this note: they take 0.04 to 0.27 s each and
check no behaviour the other tests do not.
