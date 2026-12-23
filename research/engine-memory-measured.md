# What the engine's memory holds, measured

For: item 1728, which reduces the engine's memory, the items it is split into, and item 1803, which stops holding
ended works whole.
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
| The rest, of which 1.40 is long texts | about 1.9 | few | what is left of 5.3 GB; item 1772 counted the texts |

- Test rows: 6,379,194 rows in 13,430 readings. Their lists have room for 9,030,960 rows of 96 bytes (0.87 GB), as a
  list doubles when it is full. The names take 0.65 GB, the units 0.15 GB and the machines up to 0.10 GB. There are
  23,294 distinct tests, so each name is held 274 times on average. 90% of the rows are of works that ended.
- The rest is in few allocations: the parts above already come to as many as the process has, or a little more. Item
  1772 counted the long texts in it at 1.40 GB: 1.114 GB of results of calls, 0.202 GB of texts handed in and 0.084 GB
  of the calls themselves. That leaves about 0.5 GB, which "Ended works" below divides.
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

A query may not read the returns (`back`), the calls (`halts`) or their results (`results`). Item 1772 counted those:
they are the 1.40 GB named under "The parts", so long texts were most of the 1.9 GB left over there.

## Ended works (item 1803)

A made-up store at the proportions the store's ended works had on 23 December 2026: 20 works of 53 runs and one of 590,
1,650 runs in all, on a version of the engineer's flow that is not installed, with one-byte texts. Each work's records
end in a cancel, and the engine reads each as merged. A run of the trial has one round.

### Before

Every ended work was held whole. The trial ran on the commit 24be15ae23, in CI (run 51277760758). The last column
multiplies by the 75,313 rounds of the 1,351 ended works that have rounds; it is worked out, not measured in the
installed engine.

| Held of ended works | Bytes a run | In the store, GB |
|---|---|---|
| By the driver as it opened | 18,398 | 1.39 |
| of which the CI's readings | 5,150 | 0.39 |
| Added when the rounds are judged | 801 | 0.060 |
| Added when a flow's history is put in order | 60 | 0.005 |
| The items' summaries, three copies of each (16 KB a work) | 206 | 0.02 |
| The parts of the System view | 812 | 0.061 |
| In all | 20,277 | about 1.5 |

Of the 0.5 GB with no owner, this names about 0.3 GB, for all works: the page's summaries and parts and the judged
rounds take about 0.17 GB, and the jobs and steps of the CI's readings, which the first table left out, about 0.13 GB
(4.6 KB a reading). The store's own page cache may hold up to 64 MiB more (`CACHE_KIB`); how full it is was not
measured. The rest, 0.1 to 0.2 GB, has no owner found, and is within the error of an estimate made from average works.

### Built

An ended work's records are held only while they are read. The trial is `engine-memory-measured/ended-works.patch`, on
the commit 4b48ab1fb8, in CI (run 51312856419). It gives each work the release that a work must have recorded before
its records are let go; the trial before had none, which made no difference then. It also counts the merged checks' history,
which the trial before did not make.

| Held of ended works, with none of their records held | Bytes a run |
|---|---|
| The merged checks' history, 2.46 MB in all | 1,492 |
| What the page keeps of each work: the System view's part, and what the usage and the charts read | 1,161 |
| What each work adds to the judged rounds | 801 |
| The readings of runs | 188 |
| The flow's history in order | 88 |
| The works themselves, and what the shared waits and turns keep | 130 |
| The items' summaries | 157 |
| In all, with what no line names | 4,187 |

The merged checks' history does not grow with the works: it holds the times of the latest 21 checks. The same trial
with 51 works of 53 runs, 3,293 runs in all, has 2.49 MB of it and 11.07 MB in all against 6.91 MB (run 51306748970, on
the commit f3e8c14694). So each run more takes 2,530 bytes, where it took about 20,277.

A small work takes more for each of its runs. With works of 4 runs, 1,200 works more take 43.0 MB more, 36 KB a work,
of which about 26 KB does not depend on its runs (runs 51306758206 and 51306753444, 400 and 1,600 works). Worked out for
the store, not measured in the installed engine: 0.19 GB for the runs and 0.035 GB for the works, about 0.2 GB where it
was about 1.5 GB.

The largest work, of 590 runs, takes 9.5 MB while it is held whole. The engine holds the ended works read last, up to
2,000 runs, so about 32 MB at the trial's proportions.

### How long an ended work takes to be read

In the same trials, built without optimization, from a file just written and so in the system's cache.

| | 53 runs | 590 runs |
|---|---|---|
| Read from its rows, before | 9.4 ms (mean of 20) | 97 ms |
| Read from its rows, built | 8.4 ms (mean of 20) | 88 ms |

Opening the driver over all 21 works took 450 ms before and 622 ms built, as it now also works out what the page keeps
of each work, which the first read of the page did before. The time grows with the works and no faster: 1.31 s for 400
works of 4 runs and 5.17 s for 1,600, 1.30 s for 3,293 runs. A file that is not in the system's cache was not measured.

## What a round reads of its session (observation O4029)

Each round reads again what its session holds, from the session's start (`held` in `crates/context/src/manager.rs`).
After 443 rounds in one session, as many as the longest an architect's session had, one such reading took 3.8 ms in the
same run of CI, without optimization. It is done beside the engine's loop, and a session that begins anew starts it
over. The code is left as it is.
