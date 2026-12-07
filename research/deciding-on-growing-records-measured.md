# What one decision of the walk costs as a work's records grow, and what a narrow reading would cost

For: the plan of item #724 ("read only the records a decision uses") and its reviews, who judge whether the deciding
code may keep, in memory, a way to find the records it reads, in place of reading all of them each time.
Kept: until the reading of the records by the deciding code changes again, git keeping it.

## Questions, comparisons and rejecting results, written on 2026-12-06 before any reading of a time

Questions 1 to 4 were first written for a scratch test in the library of crate `decide`, read once at the base and once
on the new code, with stand-ins for the index and the walk on it. They were written again the same day, still before
any time was read, for three reasons. The library builds no test program (`crates/decide/Cargo.toml`, `[lib] test =
false`), so that test could not run. Readings of two runs differ by up to five times
(`research/reading-the-records-measured.md`), so two tables from two commits cannot say that one reading is no slower
than the other at a size. And the change is first merged with the index built at every decision, which at the sizes of
today's works may cost more than the reads it replaces. What they ask now:

The work measured is one that does not end: a flow of ten cells in a chain and a merge whose word is never given. A
person writes the request, each cell runs once in turn (a start, a round, its end and a finish that writes one block),
and the same happens again, 41 entries each time. The records are built at about 100, 350, 1,000, 4,000, 4,571, 16,000
and 64,000 entries: 350 is the mean of today's works and 4,571 the largest (question 5). Every time is read on the
commit of the change that holds both readings, the whole one as it is at b9974d50b and the new one, by a test of
`crates/decide/tests/all/` that is not kept, in one run of the project's fast CI. That run is in the test profile,
which does not optimise the project's own crates: the engine's release build is faster, so the ratios are the result
and each time is an upper bound. The two readings are read in turn, and each time is the median of the repeats the
table names. Each size is read in two states: the work resting at its merge, and a new request just written.

1. Does one decision of the whole reading cost more than in proportion to the entries? The entries grow 4 times from
   4,000 to 16,000. A cost in proportion gives a ratio of 4, a cost in their square 16. The claim "more than in
   proportion" is rejected if the ratio is 5 or less.
2. Does one decision of the new reading, which builds its index in one pass, cost in proportion? "In proportion" is
   rejected if it takes at 16,000 entries more than 5 times what it takes at 4,000.
3. Is the new reading no slower at the sizes of today's works? Rejected if one decision of the new reading takes more
   than 1.1 times one of the whole reading at 350 entries or at 4,571, in either state. A rejection is answered in the
   change before it is merged.
4. Is the walk bounded once its index is built, and is keeping the index between decisions worth a kept structure?
   Compared: (B) building the index from the records; (C) the walk on an index already built.
   - "The walk is bounded" is rejected if (C) at 64,000 entries takes more than twice what it takes at 1,000.
   - "Keeping the index is worth a kept structure" is rejected if (B) at 64,000 entries takes less than 10 times (C) at
     64,000 entries: then building anew each time costs about the same, and nothing is kept. This pair is what the
     item that keeps the index starts from.
   Exploratory, with no criterion: `told` and `view` of both readings, and a copy of the records (`Records::clone`,
   which `stuck_blocks` makes, and `Records::before`, which `told` makes).

Asked of the owner's store through the `query` tool, on the same day:

5. How large are the works: the entries of the largest, and how many entries a day the most active add.
6. On every finished run of every work: is the version a cell consumed of a block the version its latest finished run
   that dealt with the block was told of? It is, at every place of a work, exactly where the versions told to a cell's
   finished runs that dealt with a block never go down in the order the runs finished. The claim is rejected by one run
   told an earlier version than a run of the same cell that finished before it, both having dealt with the block.
7. Are the records orderly, as a narrow reading that stops early by their order would need: no run finishes before it
   starts, no round of a run lies outside its run, no run starts from a version written after its start, and no two
   runs of one cell are open at once? Each is rejected by one row.

## What was read, on 2026-12-06

### Questions 1 to 4: read on 0d523f02f

The test `growth::the_time_of_a_decision_by_each_reading_as_the_records_grow`, which was not kept, read them in one run
of the fast CI on commit 0d523f02f (run 47645600586 of `fast.yml`), in 6.1 s. The table gives each time as the median in
milliseconds, with the number of readings in brackets. A work grows by 41 entries each time round, so the sizes lie a
few entries off the ones asked for. Not every reading was taken at every size, so that the test ends within the 8 s CI
gives one test:

- the whole reading's decision: up to 16,000 entries, where one decision took 0.34 s;
- the whole reading's `told` and `view`: in the resting state, up to 4,571 entries;
- the new reading's `told` and `view`: up to 16,000 entries.

"Check" is `check` run on an index already built, and "walk" is the walk on an index already built.

| entries | state | whole decide | new decide | Index::of | check | walk | whole told | new told | whole view | new view | Records::clone | Records::before |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 83 | resting | 0.215 (7) | 0.207 (7) | 0.087 (7) | 0.069 (7) | 0.034 (7) | 0.091 (7) | 0.220 (7) | 0.171 (7) | 0.292 (7) | 0.012 (7) | 0.013 (7) |
| 84 | request | 0.081 (7) | 0.095 (7) | 0.041 (7) | 0.046 (7) | 0.003 (7) | not read | 0.103 (7) | not read | 0.137 (7) | 0.012 (7) | 0.013 (7) |
| 370 | resting | 0.638 (7) | 0.418 (7) | 0.175 (7) | 0.227 (7) | 0.011 (7) | 0.330 (7) | 0.424 (7) | 0.825 (7) | 0.533 (7) | 0.056 (7) | 0.060 (7) |
| 371 | request | 0.494 (7) | 0.411 (7) | 0.175 (7) | 0.228 (7) | 0.003 (7) | not read | 0.413 (7) | not read | 0.524 (7) | 0.055 (7) | 0.058 (7) |
| 985 | resting | 2.484 (7) | 1.130 (7) | 0.459 (7) | 0.641 (7) | 0.011 (7) | 1.508 (7) | 1.083 (7) | 2.963 (7) | 1.403 (7) | 0.176 (7) | 0.231 (7) |
| 986 | request | 2.030 (7) | 1.108 (7) | 0.454 (7) | 0.638 (7) | 0.003 (7) | not read | 1.077 (7) | not read | 1.385 (7) | 0.145 (7) | 0.152 (7) |
| 4,019 | resting | 26.268 (3) | 4.841 (7) | 1.923 (7) | 2.886 (7) | 0.011 (7) | 19.021 (5) | 4.444 (7) | 27.779 (3) | 5.973 (7) | 0.569 (7) | 0.592 (7) |
| 4,020 | request | 22.218 (4) | 4.832 (7) | 1.927 (7) | 2.889 (7) | 0.003 (7) | not read | 4.440 (7) | not read | 5.980 (7) | 0.565 (7) | 0.589 (7) |
| 4,552 | resting | 32.562 (3) | 5.549 (7) | 2.194 (7) | 3.281 (7) | 0.011 (7) | 23.748 (4) | 5.097 (7) | 34.554 (3) | 6.840 (7) | 0.644 (7) | 0.686 (7) |
| 4,553 | request | 27.793 (3) | 5.534 (7) | 2.180 (7) | 3.300 (7) | 0.003 (7) | not read | 5.063 (7) | not read | 6.836 (7) | 0.639 (7) | 0.675 (7) |
| 15,991 | resting | 344.239 (3) | 20.764 (4) | 7.959 (7) | 12.611 (7) | 0.011 (7) | not read | 18.567 (4) | not read | 25.598 (3) | 2.253 (7) | 2.340 (7) |
| 15,992 | request | 300.592 (3) | 20.624 (4) | 7.940 (7) | 12.600 (7) | 0.003 (7) | not read | 18.394 (5) | not read | 25.547 (3) | 2.246 (7) | 2.351 (7) |
| 64,002 | resting | not read | 88.362 (3) | 33.265 (3) | 54.930 (3) | 0.011 (7) | not read | not read | not read | not read | 12.046 (7) | 12.239 (7) |
| 64,003 | request | not read | 88.491 (3) | 33.175 (3) | 54.903 (3) | 0.003 (7) | not read | not read | not read | not read | 9.063 (7) | 9.481 (7) |

Each criterion, judged as it was written above:

1. Not rejected. The whole reading's decision at 16,000 entries took 13.10 times what it took at 4,000 at rest, and
   13.53 times with a request: more than in proportion, nearer the square.
   The code at b9974d50b shows why, read and not measured. `check` matches each run against every round and every
   return, each result against every halt, each halt against every held call, finish and abandoning, and each finish
   against every start and every version put in. `read_runs` looks through every finish, abandoning, round and return
   for each run, and `read_versions` looks through every version put in for each write. For each cell and each block
   that runs it, the walk looks through every run (`consumed`) and every version of the block (`new_to`).
2. Not rejected. The new reading's decision at 16,000 entries took 4.29 and 4.27 times what it took at 4,000.
3. Not rejected. The new reading's decision took 0.655 and 0.833 times the whole reading's at 350 entries, and 0.170
   and 0.199 times at 4,571.
4. Both claims stand:
   - The walk is bounded. On an index already built, the walk took 1.02 and 0.98 times as long at 64,000 entries as at
     1,000.
   - Keeping the index is worth a kept structure. Building the index at 64,000 entries took 2,971 and 12,094 times as
     long as the walk.

   Of one decision at 64,000 entries (88 ms), 33 ms build the index, 55 ms check the records on it, and 0.011 ms walk.
   The item that keeps the index starts from these numbers: `check` costs more than building the index.

What was read with no criterion: at 4,552 entries, `told` took 23.7 ms in the whole reading and 5.1 ms in the new one,
and the view took 34.6 ms and 6.8 ms. A copy of the records (`Records::clone`, `Records::before`) takes about 12 ms at
64,000 entries, so it grows in proportion.

Commit 685e371ba changed `crates/decide/src/index.rs` after this reading. It keeps the earliest abandoning and the
highest start so far without a fallback, and it reaches a cell's and a run's lists through one function each. It reads
the same lists in the same passes. The table was not read again on it.

### The questions about the runs alone: read on d8a8bedb4

The code review asked for criterion 3 to be applied to the functions the engine calls on their own, as well as to one
decision. Those functions are `begun`, `taking_slot`, `ended` and `calls_line`, and `told` from the table above.

The four functions first built the whole index for each call. Commit bf9d10a32 makes them build only its first part,
`Runs`: where the runs are and what became of each, read from the starts, rounds, returns, finishes and abandonings.
The test `room_timing::the_time_of_the_questions_about_the_runs_by_each_reading`, which was not kept, read three
readings in one run of the fast CI on d8a8bedb4, which is bf9d10a32 plus the test (run 47701480045):

- "before": the functions as they were at b9974d50b, copied into the test unchanged;
- "runs alone": the functions as on bf9d10a32;
- "whole index": the same functions reading the whole index, as they did before bf9d10a32.

The work is the note's work, in the same two states. The test checked that the three readings give the same answer at
each size and state. Times are medians in milliseconds in the test profile, with the number of readings in brackets.

| entries | state | function | before (b9974d50b) | runs alone | whole index | runs alone / before | whole index / before |
|---|---|---|---|---|---|---|---|
| 369 | resting | begun | 0.1347 (7) | 0.1344 (7) | 0.1913 (7) | 1.00 | 1.42 |
| 369 | resting | taking_slot | 0.0847 (7) | 0.1014 (7) | 0.2007 (7) | 1.20 | 2.37 |
| 369 | resting | ended | 0.0346 (7) | 0.0999 (7) | 0.1912 (7) | 2.89 | 5.53 |
| 369 | resting | calls_line | 0.0155 (7) | 0.0999 (7) | 0.1894 (7) | 6.46 | 12.24 |
| 370 | request | begun | 0.0821 (7) | 0.0970 (7) | 0.1838 (7) | 1.18 | 2.24 |
| 370 | request | taking_slot | 0.0838 (7) | 0.0971 (7) | 0.1861 (7) | 1.16 | 2.22 |
| 370 | request | ended | 0.0344 (7) | 0.0980 (7) | 0.1851 (7) | 2.85 | 5.38 |
| 370 | request | calls_line | 0.0154 (7) | 0.0974 (7) | 0.1851 (7) | 6.32 | 12.01 |
| 4551 | resting | begun | 9.4023 (7) | 1.3574 (7) | 2.3179 (7) | 0.14 | 0.25 |
| 4551 | resting | taking_slot | 9.4212 (7) | 1.3637 (7) | 2.3147 (7) | 0.14 | 0.25 |
| 4551 | resting | ended | 1.3579 (7) | 1.3695 (7) | 2.3243 (7) | 1.01 | 1.71 |
| 4551 | resting | calls_line | 2.1563 (7) | 1.3557 (7) | 2.2976 (7) | 0.63 | 1.07 |
| 4552 | request | begun | 9.3829 (7) | 1.3770 (7) | 2.3337 (7) | 0.15 | 0.25 |
| 4552 | request | taking_slot | 9.4030 (7) | 1.3776 (7) | 2.3528 (7) | 0.15 | 0.25 |
| 4552 | request | ended | 1.3684 (7) | 1.3770 (7) | 2.3065 (7) | 1.01 | 1.69 |
| 4552 | request | calls_line | 2.1605 (7) | 1.3720 (7) | 2.3101 (7) | 0.64 | 1.07 |

From the table of questions 1 to 4 (run 47645600586), `told` at 370 entries at rest took 0.424 ms in the new reading
and 0.330 ms in the whole one, 1.28 times. At 4,552 entries it took 5.097 ms and 23.748 ms, 0.21 times.

Criterion 3, applied to each function:

- At 4,551 entries, "runs alone" holds the criterion for every function: 0.14 to 1.01 times the reading before.
- At 370 entries, it is rejected for every function except `begun` at rest. `begun` takes 1.18 times in the other state,
  `taking_slot` 1.16 and 1.20, `ended` 2.85 and 2.89, and `calls_line` 6.32 and 6.46.
- `told` is rejected at 370 entries (1.28) and holds at 4,552.
- Building only `Runs` is cheaper than building the whole index at both sizes: 0.52 to 0.70 times it at 370 entries,
  and 0.59 times it at 4,551. That measurement is the reason bf9d10a32 builds `Runs` alone for these four.

Why the rejections at 370 entries are kept, and not changed further before the merge:

- What the new reading costs more at 370 entries, per call, in the test profile:

  | function | extra cost, ms |
  |---|---|
  | `begun` | at most 0.015 |
  | `taking_slot` | at most 0.017 |
  | `ended` | at most 0.065 |
  | `calls_line` | at most 0.085 |
  | `told` | 0.094 |

  Building `Runs` takes about 0.1 ms there, whichever function asks. The readings before take less at that size
  because they build nothing: they scan each list again for each run.
- The readings before grow with the square of the runs. At 4,551 entries, `begun` and `taking_slot` took 9.4 ms
  against 1.36 ms. The works this item is for are the ones whose records keep growing.
- How often each is called was read in the code, not measured:
  - The driver asks `taking_slot` of every work it holds each time it works out a work's room. `room` calls `taken`,
    which calls `taking`, and `room` is called at nine places in `crates/driver/src/lib.rs`.
  - `told` runs once for each round given to an agent.
  - `calls_line` is read for the owner's page (`crates/driver/src/owner.rs`).
- To stay within 1.1 times at 370 entries, each of these functions would need its own reading of the lists, written apart
  from the index. For `ended` and `calls_line`, that would be a second copy of the rule the walk reads through the index.
  The item that keeps the index between decisions removes the build from every one of them.

### Whether the two readings agree

The commit that holds both readings works out both in every public function of crate `decide` that reads records, and
panics where they differ. On it, `run_tests` ran every test of the seven crates, one request or more for each crate.
"Listed" is the count of tests that `ci/fast_rust_tests.py --list` gives for the crate on 685e371ba.

| crate | commit | tests named | listed | passed | run of `fast.yml` |
|---|---|---|---|---|---|
| decide | 0d523f02f | 472 | 473 | 472 | 47645603698 |
| decide | 685e371ba | 472 | 473 | 472 | 47647614802 |
| reading | 0d523f02f | 47 | 47 | 47 | 47645597747 |
| engine | 0d523f02f | 308 | 308 | 308 | 47646089926 |
| context | 0d523f02f | 104 | 104 | 104 | 47646083578 |
| driver | 0d523f02f | 759 | 759 | 759 | 47646476431, 47646478879 |
| web | 0d523f02f | 359 | 359 | 359 | 47646959993 |
| wf-agents | 0d523f02f | 341 | 341 | 339 | 47646962825 |

The decide test not named is the timing test above, which fails on purpose with its table. On 0d523f02f, two source
guards of crate wf-agents failed on the comparing code's own text:

- `names::no_source_writes_the_number_of_a_work_or_an_item_into_a_sentence_by_a_place_that_names_nothing`: the
  comparing command wrote a work's number by hand.
- `silent::no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why`: 13 fallbacks of the new
  reading gave no reason.

Commit 685e371ba mends both. On it, both guards and `lint` passed with crate decide (run 47647614802).

Both checks fail where they should, each seen on a commit that was not kept:

- Commit 0727b0d70 makes the index give one place less than a cell consumed. Three tests of the walk failed, each with
  "the reading through the index differs from the whole reading in decide" (run 47647617000).
- Commit 69bc135b0 makes one read of the walk read every run. The test that the walk reads as many entries of a long
  history as of a short one failed: 581 entries read against 42 (run 47646086955). Its long history was then fifty
  times round, and the test took about a second, over the 0.2 s the merge check allows one test. Commit c7a058900 makes
  it eight times round, and the test takes 0.042 s (run 47704614072). With the same read made whole (commit
  fb5c79b12) it failed: 119 entries read against 42 (run 47704617699).

The architect compared the two readings on the owner's store on 2026-12-06, as the owner chose. The command
`wf-agents flow readings`, which was not kept, compares them at every place of every work of a store:

- `decide_in` in a free room and with no slot;
- `view_in` and `questions::questions`;
- `told` and `hold_in` of each run open at that place.

It reads a work on an earlier version through to the flow given, where the store keeps that version's outline, and
otherwise compares it as recorded.

The architect ran it on a copy of the engine's store, taken with `sqlite3 .backup` at 20:19 UTC, while launch 11 ran.
The program was built from the source of commit 685e371ba (`git archive`, `npm ci` and `npm run build` for the page,
then `cargo build --release -p wf-agents`). It was given the three flows the installation runs:
`target/release/wf-agents flow readings --data <the copy> --program-flow deliver --program-flow engineer
--program-flow study`. It exited with 0 after 3 min 31 s (211 s of user time, 47 MB resident). Its whole output:

```
works in the store: 731
compared: 731 (709 read through to the flow given, 22 as recorded), at 259050 places
skipped: 0
could not be read: 0
differences: 0, the first 0 of them:
```

The works compared, skipped and not read add up to 731. By `query` the same day, 731 works had been added by 20:19
UTC: 620 of flow engineer, 83 of deliver and 28 of study.

```sql
SELECT COUNT(*) AS works, MAX(number) AS highest, SUM(flow = 'engineer') AS engineer,
  SUM(flow = 'deliver') AS deliver, SUM(flow = 'study') AS study
FROM works WHERE added <= 1796588340000; -- 2026-12-06 20:19 UTC
```

### Question 5: how large the works are

The store held 724 works and 254,087 entries, counting a work's entries by the place of its last moment. The mean is
350 entries. 58 works hold over 1,000, 7 over 2,000 and 1 over 4,000: work 672, with 4,571 entries, 387 runs and 402
rounds in 2.1 days. The most entries one work added in one day (a day of UTC) were 3,039 (work 672), then 2,123 (work
532), 1,835 (work 397) and 1,708 (work 274). A work that never ends and adds as many as the busiest work did on its
busiest day would hold about 1.1 million entries after a year, and at a tenth of that rate about 110,000: 24 to 240
times the largest work of today. Within one work, the most runs of one cell were 182, the most versions of one block
289, the most halts 671, the most pauses and lettings on 34 and the most questions by name 24.

```sql
SELECT COUNT(*) AS works, SUM(p) AS entries, MAX(p) AS largest, CAST(AVG(p) AS INTEGER) AS mean,
  SUM(p > 1000) AS over_1000, SUM(p > 2000) AS over_2000, SUM(p > 4000) AS over_4000
FROM (SELECT work, MAX(place) AS p FROM moments GROUP BY work);
SELECT work, time / 86400000 AS day, MAX(place) - MIN(place) AS entries FROM moments
GROUP BY work, day ORDER BY entries DESC LIMIT 8;
```

### Question 6: the version consumed is the one the latest such run was told of

Not rejected. Of 20,159 finished runs, 27,652 pairs of a run and a block it dealt with were read, in 390 works. In
none was the run told an earlier version than a run of the same cell that finished before it and dealt with the same
block; in 114 it was told the same version again. So on these records, at every place of every work, the version a
cell consumed of a block is the one its latest finished run that dealt with the block was told of. 58 of the finished
runs do not say what they dealt with, and are read as having dealt with every block they began from. The cells and the
blocks are compared by the names the store keeps, not read through the renumberings of later versions of a flow: a
cell renumbered between two of its runs is counted as two cells here.

```sql
WITH pairs AS (SELECT work, run, block, version FROM basis WHERE version IS NOT NULL
               UNION ALL SELECT work, run, block, version FROM put_in),
told AS (SELECT work, run, block, MAX(version) AS told FROM pairs GROUP BY work, run, block),
dealt AS (SELECT f.work, s.cell, f.run, f.at AS fat, t.block, t.told
  FROM finished f JOIN started s ON s.work = f.work AND s.run = f.run
  JOIN told t ON t.work = f.work AND t.run = f.run
  WHERE (f.dealt_with IS NULL AND EXISTS (SELECT 1 FROM basis b
           WHERE b.work = f.work AND b.run = f.run AND b.block = t.block))
     OR (f.dealt_with IS NOT NULL AND EXISTS (SELECT 1 FROM json_each(f.dealt_with) j WHERE j.value = t.block))),
ordered AS (SELECT work, cell, block, run, fat, told, MAX(told) OVER (PARTITION BY work, cell, block
              ORDER BY fat ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING) AS best_before FROM dealt)
SELECT COUNT(*) AS dealt_pairs, COUNT(DISTINCT work) AS works,
  SUM(best_before IS NOT NULL AND best_before > told) AS told_earlier_than_a_run_before,
  SUM(best_before IS NOT NULL AND best_before = told) AS told_the_same_again FROM ordered;
```

### Question 7: the records are orderly

Not rejected: each of the eight counts is 0 over the whole store. No run finished or was abandoned at or before its
start, no round began at or before its run's start or at or after its finish, no round ended at or after its run's
finish, no run started from a version written at or after its start, no version was put in at or after its run's
finish, and no run of a cell started while an earlier run of that cell had neither finished nor been abandoned.

```sql
SELECT
 (SELECT COUNT(*) FROM finished f JOIN started s ON s.work = f.work AND s.run = f.run WHERE f.at <= s.at),
 (SELECT COUNT(*) FROM abandoned a JOIN started s ON s.work = a.work AND s.run = a.run WHERE a.at <= s.at),
 (SELECT COUNT(*) FROM rounds r JOIN started s ON s.work = r.work AND s.run = r.run WHERE r.at <= s.at),
 (SELECT COUNT(*) FROM rounds r JOIN finished f ON f.work = r.work AND f.run = r.run WHERE r.at >= f.at),
 (SELECT COUNT(*) FROM returned x JOIN finished f ON f.work = x.work AND f.run = x.run WHERE x.at >= f.at),
 (SELECT COUNT(*) FROM basis b JOIN started s ON s.work = b.work AND s.run = b.run WHERE b.version >= s.at),
 (SELECT COUNT(*) FROM put_in p JOIN finished f ON f.work = p.work AND f.run = p.run WHERE p.at >= f.at),
 (SELECT COUNT(*) FROM started a JOIN started b ON b.work = a.work AND b.cell = a.cell AND b.at > a.at
   WHERE NOT EXISTS (SELECT 1 FROM finished f WHERE f.work = a.work AND f.run = a.run AND f.at < b.at)
     AND NOT EXISTS (SELECT 1 FROM abandoned x WHERE x.work = a.work AND x.run = a.run AND x.at < b.at));
```

## What follows for the change

The narrow reading does not rest on questions 6 and 7. A cell's consumed version is kept as the highest version any of
its finished runs that dealt with the block was told of, which is the walk's own rule, and a read that goes back from
the newest entry stops only where what is left cannot change the answer by the order of the list itself. Questions 6
and 7 say that on today's records the shorter rule would give the same; they are no part of what the code relies on.
