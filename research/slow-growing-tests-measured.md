# What the tests that grow with the repository spend their time on

For: the work of item #1332, which makes the tests whose time grows with the repository faster (the Rust guard of
defaults, the page's guard of its sources, and the store's tests that build a file of an earlier version), and its
reviewers.
Kept: while those tests read and build as the work of #1332 leaves them; a work that changes how they do deletes it or
measures again.
Written: 2026-12-15.

## The questions, written before measuring

The readings are taken by probe tests on commits made off the work's branch and never merged, through `run_tests` in
the fast workflow (a runner of GitHub's, `ubuntu-24.04`), each probe alone in its request so that no other probe runs
beside it. Each probe takes its rounds in one process, the ways it compares alternating, and fails with its readings so
that the run's result carries them.

1. The store's tests that build a file of an earlier version. The tests' helpers run the first schema, each statement
   of each migration and the copy of each table on a connection outside any transaction, so that each statement is a
   transaction of its own on a file, with its journal written and synced; the store itself runs the migrations in one
   transaction. Comparison: the first schema brought through every migration on a file outside a transaction, the same
   with the file's syncs off, the same in one transaction, and the same in memory, three rounds. Criterion: running the
   helpers' statements in one transaction is taken where it takes at most half the time of the chain outside one (the
   median of the rounds); otherwise it is rejected and the SQL itself is the cost. The time of the older half of the
   migrations against the newer half, in one transaction, says what each migration added later costs every such test.
2. The Rust guard of defaults. Comparison: the whole check as it is against the same check with the sources scanned on
   as many threads as the machine gives (`std::thread::available_parallelism`), the largest source first, alternating,
   three rounds each, with each source's scan and the findings compared. Criterion: the threads are taken where every
   source's scan and the findings are the same and the threaded check takes at most 0.6 of the time of the check as it
   is (the median of the rounds); otherwise they are rejected.
3. The page's guard of its sources. Exploratory, as no way is chosen yet: the time of listing, reading, the parse alone,
   the `Linter` with no rule, each rule alone, the three rules together as the guard runs them, and resolving the
   configuration for each file with no code, the first round cold as the guard runs and the second warm.

## How it was measured

Two commits made off the work's branch at 16735b089 and never merged: `slow-growing-tests-measured/probes.patch` (the
store's probe, the Rust guard's probe and the first page probe; commit ca6208cf8) and
`slow-growing-tests-measured/page-workers.patch` (the second page probe, which replaced the first after it had run;
commit d41e82b59). Each probe was named alone in a request of `run_tests` on 2026-12-15, so it ran in its own fast
workflow on its own runner of GitHub's: 4 threads (`available_parallelism`), `/tmp` on the root's ext4, Node 24.21.0.
A request also runs the guard of defaults of its kind beside it (`requests` of `.config/nightly.toml`); the second page
probe waits 8 s first, so that the page's guard beside it has ended. Times are milliseconds.

## The store's tests that build a file of an earlier version (run 49691538795)

The file of a test: `synchronous` 2 (`FULL`), journal `delete`; 104 migrations.

| The first schema through every migration | Round 0 | Round 1 | Round 2 | Median |
|---|---|---|---|---|
| on a file, outside a transaction (as the tests' helpers do) | 572.3 | 442.2 | 659.6 | 572.3 |
| the same, the file's syncs off | 89.9 | 89.3 | 89.2 | 89.3 |
| on a file, in one transaction (as the store does) | 66.3 | 62.4 | 63.9 | 63.9 |
| in memory | 62.5 | 61.2 | 61.7 | 61.7 |

In one transaction the chain takes 0.11 of its time outside one: the criterion of question 1 holds. Nearly all of the
time outside a transaction is the sync of each statement's own transaction (572 against 89 with the syncs off, about
1 ms for each of some 460 statements: 334 `;` in the migrations' files, 104 records of a migration done, 26 `;` in
the first schema, counted by `grep`); the SQL itself is about 62 ms. In one transaction the first schema, the
bridge and the older 52 migrations took 22.4, 19.6 and 19.7, and the newer 52 took 45.1, 41.1 and 42.2: a migration
added now costs a test that runs the whole chain about 0.8 ms in a transaction, against about 4 to 10 ms outside one.

A test's phases, each round's reading (`kept_in` whole is the helper as it is, outside a transaction):

| Minute of the migration | The chain outside a transaction | The chain in one | `kept_in` whole | Opening the old file |
|---|---|---|---|---|
| 202611101530 (the oldest) | 21.6, 21.6, 21.0 | 1.6, 1.7, 1.9 | 32.1 to 312.2 | 64.5 to 82.9 |
| 202611261700 | 279.5, 148.5, 164.9 | 14.3, 13.8, 13.6 | 151.1 to 182.6 | 55.1 to 62.8 |
| 202612151200 | 449.7, 431.5, 402.0 | 61.7, 61.6, 64.3 | 419.9 to 477.4 | 11.5 to 12.5 |

The new file with a work took 8 to 26. So `kept_in` is the chain outside a transaction and little more; that its copy
of each table costs little because a copy of no row writes nothing to sync is a guess. Opening the old file, which the store does in one transaction after copying the
file, is the rest of the chain.

The test that brings a file through each migration in a connection of its own
(`a_file_before_each_of_the_migrations_is_brought_to_the_current_one_as_it_is_opened`), its loop alone: outside a
transaction 502.5, 434.7 and 434.0; with each migration in a transaction of its own 211.6, 201.5 and 198.2.

## The Rust guard of defaults (run 49691542321)

302 sources outside the test paths, 11,372,866 bytes; 829 Rust sources in all. The whole check and its phases:

| Way | Round 0 | Round 1 | Round 2 | Median |
|---|---|---|---|---|
| as it is (`check` of the probe, sequential) | 1,253.7 | 1,282.3 | 1,323.0 | 1,282.3 |
| the scans on 4 threads, the largest source first | 504.6 | 513.4 | 509.6 | 509.6 |
| the scans on 2 threads | 678.1 | 678.1 | 671.7 | 678.1 |
| `defaults_without_reason` itself | 1,299.5 | 1,317.9 | 1,338.1 | 1,317.9 |

The threaded check takes 0.40 of the time of the check as it is: the criterion of question 2 holds. In each of the nine
threaded and sequential checks every one of the 302 sources' scans and the findings were the same as the first
sequential check's, and `defaults_without_reason`'s findings were the same. Of a sequential check, listing took 3 to 4,
reading the sources that may call `include!` and following them 48 to 51, the scans 1,197 to 1,265, and the rest 5. The
scans on 4 threads took 447 to 455, 2.7 times faster than on one; on 2 threads 613 to 620.

In the engine's records of the fast runs of 12 to 15 December 2026, the guard took 1.42 s on average in the 153 runs of
one to three tests and 1.31 s in the 44 runs of more than forty: its time in a fast run is the runner's speed, not the
load of the tests beside it.

## The page's guard of its sources (runs 49691546134 and 49692323879)

The first run: 134 sources, 2,316,551 characters as JavaScript counts a string's length; listing 10.6, reading 4.0.

| Phase | Round 0 (cold) | Round 1 (warm) |
|---|---|---|
| the three rules together, as the guard | 4,518.4 | 1,995.1 |
| the parse alone (`parseForESLint`) | 1,613.2 | 1,455.4 |
| the `Linter` with no rule | 1,872.5 | 1,883.3 |
| the guard of defaults alone | 2,270.5 | 1,956.1 |
| the words alone | 2,051.7 | 1,957.7 |
| the text fields alone | 1,948.1 | 1,978.9 |
| the configuration of each file, no code | 49.0 | 73.6 |

The page's guard ran beside this probe, so round 0 shares the runner with it. Warm, the parse is three quarters of the
`Linter`'s time and the three rules together add about a tenth; the longest files, warm, were `console/snap.ts` (248
KB, 214), `console/ItemWindow.tsx` (190 KB, 176) and `system/timeline.js` (120 KB, 175).

The second run (exploratory: no criterion was written before it), 135 sources, 2,318,508 characters, the page's guard
beside it having ended (it took 2.25 s):

| Way | ms |
|---|---|
| 4 workers, cold, each its share of the bytes | 2,757.4 (each loaded in 553 to 567, ended at 2,516 to 2,717) |
| 2 workers, cold | 2,185.3 |
| 1 worker, cold | 2,535.9 |
| in the test's own thread, cold | 2,197.1 |
| 4 workers again | 3,271.0 |
| in the thread, warm, JSDoc parsed / not parsed | 1,720.7 and 1,523.7 / 1,563.2 and 1,575.8 |
| the parse alone, JSDoc parsed / not parsed | 1,120.2 and 1,084.0 / 1,082.3 and 1,076.7 |

Why the page's guard took 1.1 s in the fast runs of 10 December 2026 and 2.8 s in those of 15 December, by the engine's
records of the fast runs of the works added each day, read by the machine the run's `test` job took: on 12 December,
the one day with runs on both, the guard took 1.50 s on average (1.18 to 3.13, 19 readings) on the 14900K and 2.61 s
(1.98 to 3.37, 14 readings) on GitHub's runner; every run after it was on GitHub's runner, 2.83 s on 15 December (2.13
to 3.88, 32 readings). So most of the rise is the move of the fast workflow to GitHub's runner; on that runner it rose
8 in a hundred from 12 to 15 December, while the files the guard lists grew from 2,039,120 bytes at d8f418510 to
2,316,872 at 5f04e59a5 (`git ls-tree -l` and `wc -c` over its pathspecs) and two rules were added. The Rust guard of defaults shows the same step: 1.15 s on the 14900K and 1.37 s on GitHub's runner on 12
December.

Every way found the same 8 places (the probe's own files). Workers do not make the scan faster: each loads ESLint and
the parser anew and warms its own code, and four of them on the runner's four threads ended later than one thread.
Leaving JSDoc unparsed changed the parse by 1 to 3 in a hundred, inside the swing of the warm scan.

## What it says

On 2026-12-15, on GitHub's runner of the fast workflow: the store's tests that build a file of an earlier version
spend nearly all of that build in syncing each statement of the migrations, which their helpers run outside a
transaction, and one transaction cuts it to about a ninth; the Rust guard of defaults is its scans, which four threads
make 2.5 times faster with the same scan of every source; the page's guard is the parse (`parseForESLint`) and its
warming, which neither workers nor leaving JSDoc unparsed shortens. Of that parse, TypeScript's own is a tenth; the rest
is typescript-estree's tree, its tokens and its scopes (`research/page-guard-and-old-numbering-test-measured.md`).

## After the change (the work of #1332)

On 2026-12-15, in the fast workflow on GitHub's runner of four threads, by `run_tests` of the tests named. The base is
d858addbb (the work's branch before its change) and the head is the branch with the change: 08e6046b9 for the first
reading of each pair and 8fd0ec05d for the later ones (the two differ only by two lines clippy asked to be written
another way, `git diff 08e6046b9 8fd0ec05d -- crates`). The change: the helpers of the store's tests that make a file of
the first schema, bring it by the migrations and copy the rows into it run in one transaction
(`crates/store/tests/all/store/opening.rs`), and `read_each` in `crates/repo_rules/src/silent.rs` reads and scans the
sources of the guard of defaults and of the check of test modules on every thread, the largest first, and gives the
results in the order of the files.

### The store's tests that build a file of an earlier version

The 81 tests of `store::all` that call a changed helper, directly or through another (found by reading the sources of
`crates/store/tests/all/store/`), each named in one request. The sum of their times in a run, in seconds:

| Commit | Run | Sum | Tests over 0.2 s | The loop test (`a_file_before_each_of_the_migrations_is_brought_to_the_current_one_as_it_is_opened`) |
|---|---|---|---|---|
| base | 49696217762 | 64.68 | 76 | 3.230 |
| base | 49696222765 | 52.56 | 75 | 1.267 |
| head | 49695628791 | 19.45 | 53 | 0.604 |
| head | 49696226415 | 14.88 | 19 | 0.419 |

The median of the two readings of each: 58.62 s at the base and 17.17 s at the head, 0.29 of it; the loop test 2.249 s
and 0.512 s, 0.23 of it. The slowest test at the head was `store::migrate::a_file_with_a_version_of_the_old_numbering_is_given_the_names_the_migrations_of_that_version_had_done`
at 1.180 and 0.991 s (1.465 and 1.856 s at the base): it opens seven old files, each of which the store copies and brings
by the rest of the chain, which is the store's opening and not a helper of the tests. The earlier readings of the base are
noisy (the same test took 1.18 to 3.23 s in two runs of one commit), so the ratio is taken over the sums.

### The guard of defaults and the check of test modules

Each reading is the test's time in its own fast run. The guard is judged named alone, as a fast request names it: a
request runs the guard of defaults beside the tests it names (`requests` of `.config/nightly.toml`), and no group lists
the check of test modules there, so the two run side by side only where someone names both. Two checks that each read
on all four threads and are named together share the runner's four cores: the pair measures that sharing, not the
guard's time beside a request, so the guard is not judged by it. The pair's readings are kept as they are.

| Reading | Base, seconds | Head, seconds |
|---|---|---|
| the guard, named alone | 1.271 (run 49696254316), 1.273 (49696258432) | 0.519 (49696262505), 0.623 (49696265889) |
| the guard, in the pair | 1.286 (49695636725), 1.267 (49695644620), 1.525 (49695644680), 1.294 (49696230476), 1.297 (49696234387), 1.527 (49696239018) | 0.548 (49695648357), 0.978 (49695653064), 0.966 (49695657101), 1.002 (49696242638), 0.629 (49696246443), 0.615 (49696250032) |
| the check of test modules, in the pair | 0.299, 0.298, 0.364, 0.327, 0.289, 0.471 (the runs of the guard's pair readings, in the same order) | 0.205, 0.352, 0.347, 0.430, 0.208, 0.221 (the same) |

The guard named alone takes 0.41 to 0.49 of the time it takes on one thread: the criterion of question 2, 0.6, holds. In
the pair the median of the six readings of the guard is 1.295 s at the base and 0.798 s at the head, 0.62 of it (0.75 in
the first three readings, 0.485 in the last three), and the head's readings fall in two groups (0.55 to 0.63 and 0.97 to
1.00) that the base's do not. The check of test modules, in the pair, has a median of 0.313 s at the base and 0.284 s at
the head. The first three readings of each side were taken on 08e6046b9 and the later three on 8fd0ec05d. The 302
sources are the files `git ls-files` lists under `crates/` less those the declaration's `tests.rs` and `tests/**`
patterns name (15 December 2026).

### That a reading that gives the results in another order, or stops on the first fault, is found

The two new tests of `crates/repo_rules/src/silent/tests.rs` ran on commits off the branch that were never merged.
On 63dbdd713 (the new tests, the one-thread reading of d858addbb): the test of the stop that names every source that fails
failed, with one line named of three (run 49695624587), and the test of the order passed, as the one-thread reading keeps
the order. On 0fdadf9e8 (the head, with the sort of the results by the place of their file left out): both failed, the
order test for giving `large.rs` first, and the stop test for naming the failing files in the order the threads took them
(run 49695632099). On the head they pass (run 49695622997 and 49696271083).
