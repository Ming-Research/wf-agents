# What listing the observations costs, read whole and read for the ones shown

A record of two measurements, to say why `Observations::list` reads in two passes, a light one for every observation and
then the texts and the item titles of the ones it gives only, and what that does to a read of every observation
(principle `measure-speed-and-cost`). It is evidence of that choice and goes when the choice is next looked at; it
states no requirement.

## The first measurement: the list the command line asks for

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

| test | readings in milliseconds | median |
|---|---|---|
| `seed` | 39, 44, 44 | 44 |
| `all` | 243, 247, 248, 249, 250, 266 | 248.5 |
| `list` | 98, 101, 101, 102, 106, 118 | 101.5 |

The `all` and `list` rows each hold three readings on commit `844d033f3` and three on `e0ccabf22` (rewritten since from
the commits then named `a28ec0579` and `f36bf473a`, which make the same changes); the `seed` row holds the three of
`e0ccabf22`, where it was added. The two commits differ only by that added test. The code read was the
two-pass read as it stood then, which prepared the statement of each text it looked up each time (see below).

Taking the seeding off and dividing by the 20 reads: a read through `all` takes about 10.2 ms, a read through `list`
about 2.9 ms, a third.

- `list` is below `all` on this shape in every reading: the highest of its six, 118 ms, is under the lowest of `all`'s
  six, 243 ms. The proposal is not rejected.
- The read that is left in `list` is the light pass, which still goes over every observation (rows, tags, changes and the
  projects of the items); what it leaves out is decoding 965 returns and reading the titles of the items. How much of the
  2.9 ms is each was not measured. These figures were not taken again after the statements were cached (below): `list`
  looks up the texts of the 20 it gives alone.
- A fault in the text of a return that the list does not give no longer stops the list. The store tests hold that.

## The second measurement: the read of every observation, before and after

The question, put by the test review: the page asks for every observation and the engine reads its own, and both now go
through the two passes too. Is `Observations::all` on the two passes slower than the first read, which took every text in
one pass (commit `891221bb3`, where `list` was the read of every observation and a filter)? The proposal of the two
passes for the read of every observation is rejected if its median is above the first read's.

The same seeding and the same `all` and `seed` tests as above, from commit `e0ccabf22`, on three builds, each run
through `run_tests` several times on commits made for the measurement and not kept on the branch (the two tests put on
the named commit by hand):

- the first read: `891221bb3`, six readings.
- the two passes, each lookup of a text or a return preparing its statement again: the work's branch at `6558733a4`,
  six readings.
- the two passes, the statement of each lookup prepared once and kept with the connection (`cached`): the branch at
  `3347de73e` with this change, four readings.

Each reading is the time of `all` minus the time of `seed` of the same run, in milliseconds, of 20 reads:

| build | `all` | `seed` | `all` - `seed`, sorted | median | per read |
|---|---|---|---|---|---|
| first read | 196, 201, 204, 204, 215, 217 | 35, 37, 42, 42, 45, 61 | 156, 159, 159, 162, 166, 173 | 160.5 | 8.0 ms |
| two passes, statements prepared at each lookup | 237, 247, 267, 269, 274, 286 | 39, 40, 43, 49, 49, 71 | 198, 198, 204, 225, 227, 237 | 214.5 | 10.7 ms |
| two passes, statements cached | 207, 212, 214, 222 | 35, 38, 38, 40 | 172, 172, 176, 184 | 174 | 8.7 ms |

- The two passes with statements prepared at each lookup were slower than the first read in every reading: the lowest of
  their six (198) is above the highest of the first read's six (173). The proposal was rejected on this shape.
- The extra cost was guessed to be the 965 lookups of a return, each compiling its statement. Preparing each statement
  once moved the median from 214.5 to 174, about 40 ms less in 20 reads, a fifth; the number moved as the guess says.
- With the statements cached, a read of every observation is 8.7 ms against 8.0 ms for the first read, about 8 % (0.7 ms
  a read) more; the readings touch (172 of the cached build, 173 of the first). That cost is left: the two passes are
  the one way the list is read, and a path that read everything in one pass beside them would be a second way to do what
  one does (principle `solve-within-the-design-first`).
- I judged 0.7 ms a read, at 1,930 observations in the unoptimized build, too small to ask for a second path for; that is
  a judgment and not a measurement of what the owner meets. What `wf-agents observations` asks by default is read in
  about 2.9 ms against the first read's 8.0 ms.

## Not measured

The installed engine's own time of `GET /api/v1/observations`: the figures above are of the store alone in the
unoptimized build of the checks, not of the engine's loop or of its answer's size, and no installed engine was read. How
the time grows with the number of observations (only one size was tried). What the engine's own read of the observations
it added costs (it reads few, and has no run-kept ones to look up). Where the 0.7 ms a read left is spent.

## The tests

The measuring tests (`measured_seed_of_two_thousand_observations`, `measured_all_of_two_thousand_observations`,
`measured_list_of_two_thousand_observations`) and their seeding function were in
`crates/store/tests/all/store/observations.rs` on the commits `844d033f3` and `e0ccabf22` and were deleted in the work
that holds this note: they take 0.04 to 0.27 s each and check no behaviour the other tests do not. The second
measurement ran the same tests, taken from `e0ccabf22`, on the builds named above.
