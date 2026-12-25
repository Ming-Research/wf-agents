# Time the search of a failed lot takes (Whitefoot, measured on 2026-12-25)

Question: how much of the time lots spend being checked goes to the search for the first failing work, and on what.

Source: the engine's records (`lot_checks`, `timed`, `timed_jobs`, `timed_steps`) for Whitefoot, from 2026-12-22 11:00
to about 2026-12-25 09:00 UTC. A lot's check time runs from its first CI job to its verdict; overlapping lots are
counted once. Its search time runs from the first job of the search to the verdict. The build that searches the commits
all at once was installed at 2026-12-25 01:24 UTC.

| Lots started | Lots checked | Lots searched | Check time | Search time | Share |
|---|---|---|---|---|---|
| before 12-25 01:24 | 162 | 30 | 54.9 h | 9.3 h | 17% |
| after 12-25 01:24 | 12 | 5 | 7.4 h | 2.1 h | 29% |

By day, before and after together: 12-22 6%, 12-23 4%, 12-24 33%, 12-25 30%. The sample after the install is small.

- A step of the search on a failed Lean proof takes as long as one more proof check: the proof job averaged 1,078 s in
  search steps and 1,108 s in whole checks (from 12-24). Its build step restores main's kept build
  (`proof-build-cached`), so it does not start from nothing; a failed lot's own build is not kept.
- The answer is settled once every commit before the first failing one has passed. After the install, about 3,950 s of
  7,737 s of search time came after that, waiting for later commits that could not change the answer. Lot of W1935,
  W1965, W1855, W1949 (started 12-25 04:07): the first commit passed at +2,302 s and the second had failed at
  +2,283 s; the verdict was at +4,584 s, after the third commit's run and rerun. Lot started 02:07: 878 s; lot started
  03:09: 655 s; 08:33: 116 s.
- The commit of a search step is taken as ended when the last job of its CI runs ended.

## Works merged per hour with lots of at most 2 and at most 4

Question: does Whitefoot merge more works per hour with `lot_most = 2` or `4`? It was 2 until 2026-12-24 11:10 UTC and
4 after (the engine read the new value at 13:03). "Per check hour" counts the hours in which a lot was being checked.
"Check" is the median or mean time of the whole check as said in each column.

| Period (lots started) | Cap | Lots | Failed | Works merged | Per check hour | Mean passing check | Works failing at their first judgment |
|---|---|---|---|---|---|---|---|
| 12-23 10:08 to 12-24 11:32 | 2 | 65 | 16 (25%) | 87 | 3.75 | 18.4 min | 13 of 91 (14%) |
| 12-24 13:04 to 12-25 08:59 | 4 | 29 | 17 (59%) | 36 | 1.85 | 30.1 min | 13 of 43 (30%) |
| of which before 12-25 01:24 | 4 | 18 | 12 (67%) | 20 | 1.60 | 24.0 min | |
| of which from 12-25 01:50 | 4 | 11 | 5 (45%) | 16 | 2.30 | 36.1 min | |

The two caps did not run under the same conditions, so this is not a comparison of the cap alone. Under cap 4 the works
themselves failed about twice as often, checks took longer (also for the few lots of 1 and 2 works then: medians 54 and
42 min, 2 and 1 lots), and before 12-25 01:24 the search judged one commit at a time and landed no works before the
failing one. Works merged in one passing check's time: cap 2, 1.15; cap 4, 0.64 before the new search and 1.38 after it
(11 lots).

A model, not a measurement: with each work failing alone with chance p, a check time that does not grow with the lot,
and a search that takes one more check, a lot of 2 lands 1.27 works per check time and a lot of 4 1.92 at p = 0.14;
0.79 and 1.0 at p = 0.30.

## Who goes into the lot after a failed one

Of the works after the failing one, which went back to the queue with no verdict of their own: 23 passed at their next
judgment, 7 failed (23%), 6 had none yet. That is no worse than other works of the same days (30% under cap 4).
