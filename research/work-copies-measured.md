# What a copy of a work costs, how many copies the engine makes, and what sharing the work would cost

For: the plan of W2-7 ("a round shares the work instead of a deep copy") and its review, who choose how a round, a
call, a ping and a fork are given the work they read.
Kept: until the way a round is given the work changes, git keeping it.

## Questions

1. What does one copy of a work (`Work::clone`) cost, in time and in bytes, for a work of 1,000, 10,000 and 100,000
   entries of its records, built as the release profile builds it? Which parts of the work take that cost?
2. How many copies of a work does the engine make for one step, one round handed out, one ping, one tool call and one
   fork? Counted from the code, and confirmed by a counter in a test.
3. What would the same cost with the work shared: (a) the whole work behind an `Arc`; (b) a round given only what it
   reads. A third way, (c) the texts of the work shared behind `Arc` and the rest copied, was added after the first
   reading showed where the bytes are.

## How it was read

The code that read the numbers is `work-copies-measured/study.patch`, which applies to 5c50ce7cb. It was run on a
branch of its own, deleted after; none of it is in the code that is kept.

- **The work measured.** The test `copies_measured::what_a_copy_of_a_work_costs_against_sharing_it` builds a work round
  by round in the proportions of the largest work of the owner's store, work 672, as the query
  `work-copies-measured/work-sizes.sql` read them on 2026-12-07: 3,796 entries of its records, 4,284 moments, 590
  returns whose texts hold 1,806,522 characters (2,046,875 bytes), 1,349 versions of blocks holding 3,274,103
  characters (3,501,844 bytes), 354 call results holding 1,092,088 characters (1,094,062 bytes) and 77 pings. Each
  round of the test has a start, the round, a try and its measures, a spend, a return that hands in 3,062 bytes, what
  it was given, and a finish that writes 2,427 bytes. Six rounds in ten make a call with a result of 3,085 bytes. Each
  round has one version written from outside, and three rounds in ten a second, of 2,427 bytes each. One round in
  eight has a ping, and every entry has a moment. That is about 6.5 entries of the records a round, as in work 672
  (3,796 entries for 590 returns). The texts' sizes were taken from the characters the query first counted, not the
  bytes: the test's texts are 7% smaller than work 672's versions in bytes and 12% smaller than its returns, and what
  a copy of the texts costs here is low by about as much.
- **The build.** The fast CI builds the tests with the profile `ci`, which does not optimise the project's own crates.
  The patch builds the crates `work` and `decide`, where a copy runs, as the release profile does: optimised at level
  3, with no debug assertions, no overflow checks and 16 code units. Crates from outside are optimised already.
- **Time.** Each time is the median of 21 copies at 1,000 entries, 11 at 10,000 and 5 at 100,000; the time to drop a
  copy is taken in the same way. A part of the work (its records, its versions' contents, its returns, its results, the
  rest) is copied and timed alone in the same way.
- **Bytes.** A counting allocator adds up the bytes and the allocations one copy asks for. A MiB is 1,048,576 bytes.
- **Copies counted.** The patch adds to `Work` a field whose copy adds one to a counter, so that each copy of a work
  is counted. Tests of the crate `service` read the counter around each thing the engine's loop takes: a work let
  on and run until it waits for the owner, with its line's session pinged
  (`works::copies_counted::the_copies_of_a_work_as_its_rounds_are_handed_out_and_its_session_pinged`); the architect's
  build calling `look` and then `act` with a batch that adds an item
  (`works::acting::the_copies_of_a_work_as_its_calls_and_a_batch_are_made`); a fork asked of a run
  (`works::forking::the_copies_of_a_work_as_a_fork_is_asked`); and a work taken to its merge (below).
- **Runs.** Each test fails on purpose with its table, which is how a run of the fast CI gives it back. All ran on the
  runner `14900k`: the counts in runs 47811143529 (commit 52201c285 of the study's branch) and 47815130339
  (e95adaa03), the times in runs 47812626731 (ae94c5b68, without way (c)), 47813632385 and 47814256939 (both
  fb7c35051). The patch is the branch at e95adaa03.

## What was read

### Question 1: one copy of a whole work

| entries | rounds | copy, ms: the three runs | copy, ms: median | drop, ms: median | MiB | allocations |
|--------:|-------:|-------------------------:|-----------------:|-----------------:|----:|------------:|
| 999 | 153 | 0.341, 0.187, 0.275 | 0.275 | 0.094 | 2.0 | 4,208 |
| 10,000 | 1,538 | 28.526, 4.083, 7.202 | 7.202 | 1.622 | 20.2 | 42,012 |
| 100,001 | 15,384 | 92.435, 53.081, 110.149 | 92.435 | 22.819 | 202.5 | 420,136 |

The bytes and the allocations are the same in each run. The times of the three runs differ by up to seven times at
10,000 entries, so a time here is known to within that spread, not better. From 10,000 to 100,000 entries the median
grows 12.8 times for ten times the entries.

Each part copied alone, the median of the three runs in ms, with its MiB:

| entries | records | contents of versions | returns | results of calls | the rest |
|--------:|--------:|---------------------:|--------:|-----------------:|---------:|
| 999 | 0.049 (0.1) | 0.060 (0.9) | 0.060 (0.6) | 0.010 (0.3) | 0.035 (0.2) |
| 10,000 | 0.568 (1.4) | 2.143 (8.6) | 1.406 (5.6) | 0.205 (2.8) | 0.409 (1.9) |
| 100,001 | 11.315 (13.8) | 29.539 (85.7) | 16.221 (55.9) | 11.323 (28.3) | 12.526 (18.7) |

"The rest" is the moments, the tries, the measures, the spends, what each round was given, the calls asked and the
pings. The three maps of texts (contents, returns and results) take 169.9 of the 202.5 MiB at 100,000 entries (84%),
and 57.1 of the 80.9 ms the parts take there by their medians (71%).

### Question 2: the copies the engine makes

Every round, ping, call handed to the tools, release and fork the loop hands out is given `Arc::new(kept.work.clone())`,
a whole copy of the work, which its carrier holds for as long as it runs (crates/service/src/lib.rs at 5c50ce7cb: 1761
a round, 1788 a ping, 1839 and 1931 a call, 1957 a release, 3136 a fork, and 700 each work with a fork left open when
the engine starts). A batch of `act` is tried on a copy of the asking work, and of each work it changes, before
anything is kept (crates/driver/src/batch.rs 576, 1375 and 1380).

In the first test, a work let on and run until it waits for the owner, its line's session pinged:

| what the loop took | copies of a work | rounds, calls and lettings go handed out |
|--------------------|-----------------:|-----------------------------------------:|
| the owner lets the work on | 1 | 1 |
| a try begun (`Ran`), three times | 0 | 0 |
| a round returned, its next round handed out, twice | 1 | 1 |
| a round returned, nothing handed out | 0 | 0 |
| a look, and a ping handed out | 1 | 0 |

In the second, the architect's build calling `look` and then `act`:

| what the loop took | copies of a work | rounds, calls and lettings go handed out |
|--------------------|-----------------:|-----------------------------------------:|
| the root added and let on | 1 | not counted |
| a round returned calling `look`, answered at once, and the next round handed out | 1 | 1 |
| a round returned calling `act`, the batch made | 1 | 0 |

In the third, a fork asked of a run: one copy as it is asked, and none from then until its end.

A fourth test, added after the first three were read
(`works::copies_counted::the_copies_of_a_work_taken_to_its_end_against_what_was_handed_out`, run 47815130339 at
e95adaa03), takes the trial's work to its merge, answering the owner's calls as they come. In 13 things taken the loop
made 12 copies, and handed out 10 rounds, 1 call (the build's call of the CI, handed to the tools) and 1 letting go.
No thing taken made more or fewer copies than the things it handed out.

So a step makes one copy for each thing it hands out, and none where it hands out nothing. One round handed out makes
one copy; one ping, one; one call handed to the tools, one; a call of `look`, none, as the loop answers it at once; a
batch of `act`, one of the asking work, and by the code one more of each work it changes; one release, one; one fork,
one when it is asked and none after. A fork left open at a start makes one by the code; no test counted it.

How many a day: work 672 had 590 rounds, 354 calls and 77 pings over the 3.2 days from its first moment to its latest,
read from the store on 2026-12-07. That is about 320 things handed out a day, each a copy, or fewer where a call was
one of `look`.

### Question 3: what sharing would cost

- **(a) The whole work behind an `Arc`.** One `Arc::clone` took about 11 ns in each run (from 10.8 to 21.7 ns). But
  the driver goes on changing the work it holds while a round runs, and a round's carrier reads its copy for the whole
  round. With the work held behind an `Arc` and changed through `Arc::make_mut`, the first change after a hand-out
  finds the carrier still holding the work, and copies it whole. That is the same one copy for each thing handed out,
  made at the next step instead of at the hand-out: (a) saves nothing by itself. Worked out from the code, not
  measured.
- **(b) A round given only what it reads.** A round's readers read the records (the context manager, the sessions, the
  budget) and any version of any block (the tool `version`). Given the records and the rest but no text, a copy at
  100,000 entries is 13.8 + 18.7 = 32.5 MiB and about 11.3 + 12.5 = 23.8 ms (worked out from the medians of the parts).
  The texts it reads would still have to come from somewhere, and every reader of the round's work would change.
- **(c) The texts shared.** The same three maps with each text behind an `Arc`, so that a copy of a map copies its keys
  and one pointer for each text, took 1.371 and 3.309 ms at 100,000 entries in the two runs that read it, and asked
  for 2.5 MiB (0.120 and 0.158 ms, 0.3 MiB, at 10,000). With the rest copied as now, one copy at 100,000 entries would
  take about 11.3 + 12.5 + 1.4 to 3.3 = 25 to 27 ms and 13.8 + 18.7 + 2.5 = 35.0 MiB: 3.5 times less time and 5.8
  times fewer bytes than now (worked out from the parts). At 10,000 entries: about 1.1 ms and 3.6 MiB.
- **Lists in shared chunks** (frozen chunks of 1,024 entries behind `Arc`, and an open tail; way 1 of the plan). A copy
  then copies at most 1,023 entries of each list and one pointer for each chunk: about the parts of the 1,000-entry
  row, 0.049 + 0.035 = 0.084 ms for the records and the rest, at any size (worked out, not measured). The maps of texts
  would still need (c).

## What follows

- At today's sizes a copy costs little. Work 672, at 3,796 entries, lies between the first two rows: at most about 7
  ms and about 8 MiB a copy.
- A work that never ends grows. At 3,039 entries a day, the most one work added in a day
  (`research/deciding-on-growing-records-measured.md`), it reaches 100,000 entries in about a month. There one copy
  takes 53 to 110 ms of the loop, which serves every work, and holds 202.5 MiB for as long as its round runs. At about
  320 copies a day that is about 30 s of the loop a day, and with a round, a call and a ping out at once about 600 MiB
  held in copies beside the work itself.
- Sharing the texts (c) removes 84% of the bytes of each copy at every size, and most of its time. It keeps the copy in
  proportion to the entries, at about a quarter of today's time and a sixth of its bytes.
- The whole work behind an `Arc` (a) saves nothing while a round holds it, and a round given only what it reads (b)
  costs about as much as (c) and changes every reader of a round's work.
- What is left after (c) is the records and the rest, in proportion to the entries. A work that holds only a recent
  part of its entries (W2-6b) bounds them: at 10,000 entries a copy with its texts shared is about 1.1 ms and 3.6 MiB.
  Lists in shared chunks would bound them as well, at about 0.1 ms, and would change every reader that takes a slice
  of a list.

## After the texts were shared: the same measurement again

W2-7b made the work hold each text of its versions, returns and call results behind an `Arc`, shared by its copies:
way (c), taken over (a) and (b) for the reasons under "What follows" above. The choice was an engineering one, made
from these numbers; the owner made none. The plan expected about 35 MiB and 25 to 27 ms for one copy at 100,000
entries.

**How it was read.** The same test, on the same runner, at the same sizes, the same day, in four runs of the fast CI.
The four test jobs ran at the same time on the runner: they started between 12:26:00 and 12:26:05 UTC and ended by
12:26:20. Their times disturbed each other, so a time of one run is not to be compared with a time of another. The
bytes and the allocations are counted, not timed, and are exact. For time, the fair comparison is the one inside each
run after, where the same process times both copies (below).

- **Before.** `work-copies-measured/study.patch` applied to ed8fd8ec2, the base of W2-7b: runs 47820007380 and
  47820017614.
- **After.** `work-copies-measured/after.patch` applied to b8d6d6a34, the first commit of W2-7b: runs 47820011901 and
  47820022556. The patch is the same test, with two changes:
  - the work's texts are put in shared, as the work now holds them;
  - the column of way (c) is replaced by a copy that copies the texts too, as a copy of the work did before. It copies
    the same records and the rest, the contents as a map of strings, and the returns and results in maps of the
    work's own kind (`Keyed`), so that the same process reads both copies.

One copy of a whole work, in ms for each run, then its MiB and allocations:

| entries | before, ms | MiB | allocations | after, ms | MiB | allocations | after, texts copied as before: ms (MiB) |
|--------:|-----------:|----:|------------:|----------:|----:|------------:|----------------------------------------:|
| 999 | 0.285, 0.261 | 2.0 | 4,208 | 0.099, 0.099 | 0.4 | 2,843 | 0.179, 0.227 (2.0) |
| 10,000 | 6.326, 8.974 | 20.2 | 42,012 | 1.267, 1.072 | 3.9 | 28,322 | 5.834, 3.655 (20.1) |
| 100,001 | 68.704, 55.768 | 202.5 | 420,136 | 23.046, 19.557 | 39.0 | 283,215 | 41.161, 38.792 (200.8) |

The parts of the work after, in ms for each run, with their MiB:

| entries | records | contents of versions | returns | results of calls | the rest |
|--------:|--------:|---------------------:|--------:|-----------------:|---------:|
| 999 | 0.039, 0.046 (0.1) | 0.011, 0.014 (0.0) | 0.003, 0.003 (0.0) | 0.001, 0.002 (0.0) | 0.026, 0.031 (0.2) |
| 10,000 | 0.495, 0.398 (1.4) | 0.149, 0.110 (0.3) | 0.043, 0.028 (0.2) | 0.026, 0.017 (0.1) | 0.352, 0.287 (1.9) |
| 100,001 | 5.940, 5.896 (13.8) | 2.709, 2.462 (3.3) | 0.344, 0.361 (2.2) | 0.203, 0.193 (1.0) | 6.776, 5.961 (18.7) |

**What the numbers say.**

- At 100,000 entries, one copy asks for 39.0 MiB in place of 202.5, about a fifth. In the same process, a copy with
  the texts shared takes 19.6 to 23.0 ms and one that copies the texts as before 38.8 to 41.2 ms: about half the time.
  At 10,000 entries, the same comparison gives 1.1 to 1.3 ms against 3.7 to 5.8 ms, and 3.9 MiB against 20.1. The
  runs before, at 55.8 to 68.7 ms, ran beside the runs after, and their times are not the comparison.
- The time came out below what the plan expected, and the bytes 4 MiB above it. The plan's figure took the maps of
  texts from way (c) above, which copied plain maps built in one pass: that column took 2.5 MiB for all three. Here
  the three take 6.5 MiB: 3.3 for the contents, 2.2 for the returns and 1.0 for the results. Two causes fit, and
  neither was measured apart, so both are guesses. The returns and the results are maps of the work's own kind
  (`Keyed`), which copy two maps of keys beside the values. And a map built one key at a time, as the work's maps
  are, may keep its nodes about half full, a shape its copy keeps, where a map built in one pass fills them. The
  copy of the records and the rest is unchanged, 13.8 and 18.7 MiB, and is now most of a copy.
- What is left grows in proportion to the entries, as the plan said. A work that holds only a recent part of its
  entries (W2-6b) bounds it: at 10,000 entries a copy is now about 1.2 ms and 3.9 MiB, measured.
- A copy still copies whole two things the study's work does not hold at their real size: the readings of the CI
  (`Work.timed`), each of which holds the unit and the name of every test the run reported, and the input of each call
  (`Work.halts`). Read from the store on 2026-12-07 (`work-copies-measured/work-sizes.sql`): work 709's readings hold
  40,474 tests, whose units and names come to 4,555,012 bytes; work 672's calls are kept in 585,533 bytes, each as the
  call's name and input. What a copy of either takes in memory was not measured.
