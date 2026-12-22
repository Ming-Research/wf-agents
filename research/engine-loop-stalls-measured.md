# What the engine's loop stalls on, measured

For: item 1721, which ends the stalls, and the items that take on the memory after it.
Kept: until those items have merged; the numbers a decision cites stay in git.

## Questions

1. In what does the loop spend the seconds it stalls for?
2. What does each part of that work cost at the size of the installed store, and which part grows with the records?
3. What does the process hold in memory for the same records?

## Which event a stall follows

The engine keeps, for each minute, how long its loop took over the one thing that took longest
(`load_samples.loop_longest_ms`), and not what it was. Every thing that happens to a work is kept with the time the
loop took it up (`moments.time`), and while the loop is held no other is kept. So where the time from one moment to the
next is the minute's longest time, to within -1 and +2 ms, the first of the two is what the loop was held by, or came
just before it. The queries read `load_samples`, `moments`, `written`, `timed`, `done`, `returned` and `merges` on 22
December 2026, for the minutes over 1 second of three launches of the engine.

| What the stall follows | Launch 55 | Launch 57 | Launch 60 | In all |
|---|---|---|---|---|
| A call of `run_tests` that ended, its result written to the work | 24 | 1 | 22 | 47 |
| A round that came back | 11 | 9 | 3 | 23 |
| A full run whose tests' times were kept | 4 | 0 | 2 | 6 |
| Anything else | 3 | 1 | 2 | 6 |
| In all | 42 | 11 | 29 | 82 |

- 131, 48 and 123 minutes were over 1 second in the three launches: a stall is matched only where its moment is alone
  in the time, so 82 of 302 are, and the shares above are of those.
- Of the 20 rounds that came back in launches 55 and 57, 17 came within 30 seconds after a merge of their project. The
  other three came 199, 205 and 555 seconds after one. No run of the project had started since the merge before any of
  the 20.
- The four full runs of launch 55 had 8,995 to 9,213 tests each.
- The reads of the item list are not the longest things. In launch 60 the slowest answer of `GET /api/v1/items` was shorter than
  the longest thing in 83 of the 123 minutes, and within 50 ms of it in 12.
- The stalls are older than launch 60: launch 53 had 265 minutes over 1 second of 1,466.

## How much of the busy time that explains

The longest thing of a minute is not all that keeps the loop busy. Launch 60, read on 22 December 2026 from
`load_samples`, `request_samples` and the versions of `test_runs`, had 211 minutes by then:

- The loop was busy 2,192 s of 12,660 s, and 766 calls of `run_tests` ended. At the trial's 1.4 s each they are about
  1,070 s, about half. Each merge adds about 3 s.
- In the 25 minutes in which no call ended the loop was busy 4.1 s a minute, and its longest thing took 0.66 s, on
  average.
- 31,332 of the 32,747 requests were `GET /api/v1/items`. Each goes through every work on the loop. What one takes there
  is not known: the time kept of a request includes its wait for the loop.

So about half of the busy time has no measured cause. The sample keeps one longest time a minute, which many short things
never are: only the time by kind of thing would tell.

## What each part costs

Two trials on GitHub's runners, each once, with made-up records of the installed store's size on 22 December 2026.

`engine-loop-stalls-measured/loop_cost.rs`, as an example of the crate `driver` built for release on `ubuntu-24.04`:
two projects, one of 294 merged works with 605 full runs growing from 1,500 to 9,365 tests and 9,770 fast runs, one of
525 merged works with 656 full runs of 2,000 to 4,185 tests and 9,938 fast runs. Medians of five, in milliseconds.

| Part | When it runs | First project | Second project |
|---|---|---|---|
| Every merged check made again (`timed::history`), and the old ones dropped | the first ask after a merge | 1,558 + 261 | 892 + 519 |
| The names of every test in them (`timed::known_tests`) | the same ask | 1,533 | 1,458 |
| The facts of the work's tests (`timed::facts`), which makes those names again | each call of `run_tests` that ends | 1,379 | 1,491 |
| The same facts with no merged check to name the tests of | | 0.1 | 0.1 |
| One merged check (`timed::Merge::of`) | what one merge adds | 9.3 | 2.4 |
| The suites by machine | the first engine round after a merge | 134 | 91 |
| What the System page says of them (`timed::tested`) | the first read after a merge | 188 | 113 |
| The fast requests, what they usually take, the tests' medians | each call of `run_tests` asked for | 35 | 39 |
| The slow steps | each fast run read | 17 | 17 |
| Whether main is red | each event | 0.1 | 0.1 |

So the first ask after a merge costs about 3.4 and 2.9 seconds, and each ended call about 1.4 seconds, nearly all of it
in making the same set of names again from every merged check there has been. Both grow with every merge.

`engine-loop-stalls-measured/save_cost.py`, which replays the statements that keep a full run, against 6,130,800 rows
of `timed_tests`. One run of 9,360 tests is kept in one transaction. Medians of seven, in milliseconds, of the second of
two turns; the last two rows were tried once.

| What is changed | `ubuntu-24.04` | `macos-15` |
|---|---|---|
| Nothing | 350 | 408 |
| A page cache of 64 MiB for SQLite's default 2 MB | 373 | 374 |
| The tests' numbers known, and the rows written in their order | 353 | 394 |
| No checkpoint at the commit | 198 | 295 |
| All three | 185 | 102 |
| The index by test (`timed_tests_by_test`) taken out | 106 | 83 |
| The index taken out, the numbers known and in order | 20 | 23 |

The index is what costs: a run touches one page of it for nearly every test, some 38 MiB of pages, and the commit then
copies them from the log into the file, since SQLite makes that checkpoint on the connection that commits. In the
records the time from a full run of `ci.yml` to the next moment is at least 580 ms in launch 60 and 788 ms in launch 55,
so the installed machine is slower than both runners. Why it is slower was not looked into.
`timed-tests-index-measured.md` measured 168 ms at 1.5 million rows, and left the real cost to be read.

## What is held in memory

The same made-up records, in the first trial: 5,487,362 readings of a test in the works' records take 1,826 MiB, since
each holds its own copy of the test's unit, name and machine. The merged checks of the first project, which copy them
again, take 735 MiB for 1,599,170 tests. Those of the second, 1,623,515 tests, were made in memory freed before, so
their size is not told apart. The texts of the works are 335 MB (`contents`, observation 2335). The memory of the
installed process itself was not read.

## After the change

Both trials again on 22 December 2026, with the same made-up records, on a commit of no branch that held the trial
programs and a workflow to run them. `loop_cost.rs` reads the checks as they are now kept; the form that measured the
table above is in this file's history. `save_cost.rs` keeps a full run of 9,360 tests through the store's own save, with
6,130,800 rows of `timed_tests` held and, in the changed code, the checkpoint running beside every second; the same
program without its lines from `// beside begins` to `// beside ends` ran against main at 62fac009, in the same job.

On `ubuntu-24.04`, medians of five, in milliseconds:

| Part | First project | Second project |
|---|---|---|
| The first ask after a merge: the check added, the suites worked out | 86.5 | 34.4 |
| The facts of the work's tests, at each call of `run_tests` that ends | 0.1 | under 0.1 |
| Every merged check made again, now only at the first ask after a start | 1,506 | 1,492 |
| What the System page says of them (`History::tested`) | 141 | 55 |

On `macos-15`, medians of seven, in milliseconds, in two turns:

| Keeping one full run | First turn | Second turn |
|---|---|---|
| With the change | 139 | 137 |
| As on main | 536 | 321 |

## What this does not show

- That a stall matched by time was in the part named: that the first ask after a merge makes the checks again is read
  from the code, and the trial's costs are the size of the stalls. The test of it is the installed engine with the
  change.
- What the six other stalls, the 220 minutes not matched and the other half of the busy time were. Keeping with each
  sample what the loop spent on each kind of thing tells it.
- That the trial's times are the installed machine's.
