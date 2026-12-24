# Lots estimated: what checking and merging several works together should give

#845 checks and merges the works of a project in lots of up to `lot_most`, its first part each step of the search for
the first red commit a whole run of the full workflows; since #907 a step runs only what failed on the lot's last
commit, measured in `lot-search-steps-measured.md`. This file keeps the estimate it rests on, from #789's
conclusion (the store, work W789, block `conclusion`, version 224), so that the measurement after launch (the fourth
part) can judge it with the same method and the same queries.

Whom it serves: that measurement. Where: `research/`, with its queries (`merge-lots-estimated.sql`) and its simulation
(`merge-lots-estimated.py`). When it is removed: once the measurement after launch has judged the estimate and keeps
its own numbers.

## The numbers the estimate rests on

Whitefoot, 12-06 00:00 to 12-07 18:30 PST, read again on 12-08 with the tool `query` (each a query of the `.sql`):

| Number | The conclusion | Read again | Query |
|---|---|---|---|
| Checks that passed | 66 of 82 that gave a result | 66 `yes`, 26 `no` | Q1 |
| Merges into main | 62, 3 of them with no `merges` row; 13 on 12-06 | 59 rows of `merges`, 13 on 12-06 | Q2 |
| A round of the check that passed alone, 12-07 | mean 513 s over 35 rounds, the merge included | mean 513.9 s over 55 rounds, the merge left out | Q3 |

The `no` of Q1 counts every choice of no, a conflict and a fault of a gate included; the conclusion's 16 reds are the
runs of the full workflows that gave a red, classed by reading each round's `check` (10 for reasons no work made, 12.2 %
of the runs; 6 by the works, 7.3 % of the works). Q3 counts the rounds of the whole day, the conclusion's those up to
18:30; the mean is the same. The other numbers of the conclusion (the slots, the time a work holds a slot, the queue,
the job minutes of a run) do not enter the estimate below, and were not read again.

## The estimate: works merged an hour, and full runs a merge, while works always wait

The simulation follows section 5 of the conclusion; its docstring states the method. The conclusion's table, for lots
of at most 1 to 4 (works an hour / runs of the full workflows a merge):

| at most | 12-06 and 12-07 (q 7.3 %, r 12.2 %) | lowered (q 5 %, r 2 %) | q 3 %, r 2 % | q 10 %, r 2 % |
|---|---|---|---|---|
| 1 | 5.8 / 1.22 | 6.5 / 1.07 | 6.7 / 1.05 | 6.2 / 1.13 |
| 2 | 10.4 / 0.65 | 12.1 / 0.56 | 12.7 / 0.54 | 10.7 / 0.62 |
| 3 | 13.9 / 0.45 | 16.5 / 0.39 | 17.9 / 0.37 | 13.7 / 0.44 |
| 4 | 17.3 / 0.36 | 20.9 / 0.30 | 23.0 / 0.28 | 16.6 / 0.35 |

What `python3 research/merge-lots-estimated.py` printed on 12-08 (20,000 lots a cell, seed 1, 0.6 s on one core):

| at most | 12-06 and 12-07 | lowered | q 3%, r 2% | q 10%, r 2% |
|---|---|---|---|---|
| 1 | 5.7 / 1.23 | 6.6 / 1.07 | 6.7 / 1.05 | 6.2 / 1.13 |
| 2 | 10.2 / 0.66 | 12.1 / 0.56 | 12.7 / 0.54 | 10.7 / 0.62 |
| 3 | 13.4 / 0.47 | 16.6 / 0.39 | 17.8 / 0.37 | 13.5 / 0.44 |
| 4 | 16.6 / 0.37 | 20.7 / 0.30 | 22.9 / 0.28 | 16.2 / 0.36 |

The two differ by 4.4 % at the most (0.47 against 0.45). For lots of 6 or more, at the reds of the two days, the
script gives fewer works an hour than the conclusion (16: 29.2 against 37.3): the conclusion's script was not kept,
and how it found several reds of one lot is not said; a guess is that it searched them at once. Only lots of up to 4
are estimated here.

What `python3 research/merge-lots-estimated.py --full-steps` printed, each step of the search a whole round, as the
first part of #845 did (what a step that runs only what failed gives is in `lot-search-steps-measured.md`):

| at most | 12-06 and 12-07 | lowered | q 3%, r 2% | q 10%, r 2% |
|---|---|---|---|---|
| 1 | 5.7 / 1.23 | 6.6 / 1.07 | 6.7 / 1.05 | 6.2 / 1.13 |
| 2 | 9.5 / 0.74 | 11.5 / 0.61 | 12.3 / 0.57 | 9.7 / 0.73 |
| 3 | 11.2 / 0.63 | 14.3 / 0.49 | 16.1 / 0.44 | 10.6 / 0.66 |
| 4 | 13.3 / 0.53 | 17.3 / 0.40 | 20.3 / 0.35 | 12.1 / 0.58 |

## What rejects the estimate, stated before launch

The measurement after launch takes a project that declares `lot_most` above 1, over days in which works waited for the
turn most of the time, and runs the simulation again with the q and r it measured. The estimate is rejected where:

- **Merges an hour**: the merges (Q2 over the days measured) an hour of waiting works are fewer than 0.8 times what the
  simulation gives for the declared `lot_most` with the measured q and r.
- **Full runs a merge**: the runs of the full workflows the check asked for (`timed`, source `full`, by asking and
  commit) a merge are more than 1.25 times what the simulation gives. The runs of a step of the search are kept as
  `search` since #907 and are not counted, as the simulation with `--step-seconds` counts none.
- **Share of red lots**: the share of lots of more than one whose verdict is `failed` (Q4) is more than 1.25 times
  1 − (1 − q)^n, n the mean size of those lots.
- **Steps a search**: the mean `steps` of the failed lots (Q4), the commits judged, is above ceil(log2 n) for the
  largest n declared where the host halves, or above n − 1 on GitHub, which judges every commit before the last at once
  (#1983), in the time of one judgment.
- **Reds only together**: of the works a lot sent back (outcome `failed`, the red work), more than a third pass their
  next check unchanged, alone or in a lot without the works before them: the estimate takes a work's red as its own.
