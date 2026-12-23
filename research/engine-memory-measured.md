# What the engine's memory holds, measured

For: item 1728, which reduces the engine's memory, and the items it is split into.
Kept: until those items have merged; the numbers a decision cites stay in git.

## Questions

1. Is the process's memory in use, or freed and not given back? Does it grow as the engine runs?
2. How much does each part take, at the size of the installed store?
3. What would a list of tests take with each test's name held once?

GB here is 10^9 bytes. `vmmap` and `footprint` print 2^30 and 2^20 bytes as G and MB.

## The process

The installed engine, build 08652afcde, on 22 December 2026, read with `vmmap -summary` and `footprint`.

- Its allocator holds 29.1 million allocations of 5.3 GB (4.9G as printed), with 5% lost between them. So the memory
  is in use: giving freed memory back would gain little.
- Its footprint was 5,505 MB at 31 minutes after the start, 5,516 MB at 34 and 5,517 MB at 37. The first reading of the
  day, at 24 minutes, was 5,476 MB. In this time it hardly grew. No longer run was read, so a slow growth over days is
  not ruled out.

## The parts

This section is the engine before item 1728's change. Counts are from queries of the store on the same day. "Trial" is
a test that counts what the allocator is asked for, rounded up to size classes. It ran in CI on the commit e0f562c81e
(run 51155848830), with `engine-memory-measured/trial.patch` as commit 47a0ad2ce5 has it. It ends in a failure whose
words are the numbers.

| Part | GB | Allocations, million | How it is known |
|---|---|---|---|
| Test rows of the readings | 1.78 | up to 19.1 | arithmetic on counts |
| What is held of each run beside texts | about 1.1 | about 10.6 | trial, times 1,760 works |
| Merged checks' history, 2 projects | 0.16 | 2.2 | trial, times 2 |
| Texts of the blocks' versions (`contents`) | 0.35 | 0.3 | query |
| The rest | about 1.9 | few | what is left of 5.3 GB |

- Test rows: 6,379,194 rows in 13,430 readings. Their lists have room for 9,030,960 rows of 96 bytes (0.87 GB), as a
  list doubles when it is full. The names take 0.65 GB, the units 0.15 GB and the machines up to 0.10 GB. There are
  23,294 distinct tests, so each name is held 274 times on average. 90% of the rows are of works that ended.
- The rest is in few allocations: the parts above already come to as many as the process has, or a little more. So it is
  large texts, not small structures. The texts not counted above are those of what each round handed in, of the results
  of calls and of the calls themselves, which a query may not read. Two parts of them are known: 0.19 GB of texts handed
  in, each also in `contents`, and at most about 0.25 GB of results of `run_tests`. The rest of them is inferred, not
  measured.
- The copy of the results of `run_tests` in the datum `test_runs` is 0.10 GB of `contents`, in 21,798 versions. By the
  words that say a result was cut, 697 versions in 202 works were cut to 20,000 bytes or less, of results that come to
  163 MB whole, the largest 34 MB.

### What is held of a run

A made-up work at the store's average proportions (43 runs) takes 620 KB beside its texts, and 1,760 of them 1.1 GB. One
of 430 runs takes 4.8 MB. The real works are not all average, so the total is an estimate.

| Part, for the work of 43 runs | KB |
|---|---|
| The index kept of the records | 187 |
| The records | 83 |
| The tally: its samples, its detail, the rest | 51, 28, 67 |
| What each round measured | 39 |
| What came back, without its texts | 30 |
| The rounds as the waits read them | 26 |
| The times of its entries | 25 |
| The versions' keys | 22 |
| Everything else | 62 |

No part but the index is large. The index of every work comes to about 0.33 GB. An ended work's could be dropped, but
each read of the work would then build it again, and the lists of the page read every work.

## With each test's name held once

The build holds each test's unit and name, and each machine's name, once for the process. A row of a reading is 40
bytes that points at them, and a loaded or newly made list has no spare room. The first trial of this had its own layout
with `Arc`s, at 48 bytes a row: a reading of 9,400 tests took 0.46 MB in one allocation, 0.31 GB for every reading in
the store.

The trial was run again on the built layout: `engine-memory-measured/trial.patch`, on the commit 206f63acff, in CI
(run 51160394271).

| Measured in the trial | Before | Built |
|---|---|---|
| A reading of 9,400 tests | 2.78 MB, 28,201 allocations | 0.39 MB, 1 allocation |
| History of 25 merged checks of 9,400 tests | 80 MB | 7.8 MB, 39,302 allocations |
| Peak while 150 merged checks are made into the history | 533 MB | 52 MB |
| The names of 9,400 tests and a machine, held once | (in every copy) | 1.7 MB, 20,372 allocations |

The built figures for a reading and a history leave the names out, as the process holds them once.

Worked out from these and the counts above, not measured in the installed engine:

| Part | Before, GB | Built, GB |
|---|---|---|
| Test rows of the readings, 6,379,194 rows | 1.78 | about 0.27 |
| Merged checks' history, 2 projects | 0.16 | about 0.016 |
| Names of 23,294 tests, held once | (in the two above) | about 0.004 |

The other parts are unchanged: what is held of each run, the texts of the blocks' versions and the rest.

The history of merged checks is made at the first use after a start, and holds every merged check at once while it is
made. The installed engine has 763 such checks in two projects, but its footprint never passed 5,678 MB, 161 MB above
what it settled at, so how much of the peak it met before the change is not known.

## The long texts of ended works (item 1763)

Queries of the installed store on 22 December 2026. A work counts as ended where it has a row of `released`.

| Texts | Bytes | Of ended works | How it is known |
|---|---|---|---|
| Versions of blocks (`contents`) | 358 million | 328 million (92%) | query |
| of which the datum `test_runs` | 106 million | not split | query |
| Filled and given (`filled`, `given`) | 18 million | not split | query |

A query may not read the returns (`back`), the calls (`halts`) or their results (`results`), so their sizes are not
measured here. The 0.19 GB of texts handed in and the at most 0.25 GB of results of `run_tests` above are the figures
there are. The long texts are therefore not shown to make up the 1.9 GB left over by the table of parts.
