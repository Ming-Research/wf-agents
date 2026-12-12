# The index on the times of a test, measured

Measured on 12 December 2026, on a laptop, with Python's `sqlite3` (SQLite's default settings, not the engine's), on
a table of the shape of `timed_tests` filled with synthetic rows. The numbers say how the index changes the cost of
one write and one read; they are not the real store's.

## Question

The times of a test (`timed_tests`) are looked for by the test's number, and its key begins with the work, so every
lookup by test reads the whole table. The real table held 2,839,211 rows on 12 December 2026 and a lookup joining it to
`test_names` was stopped at the 5 s bound of the tool `query`. Does an index on `(test, work, at)` bring a lookup under
that bound, and what does it cost each full run that writes about 9,000 tests?

Rejected if: a lookup by test is not at least 100 times faster, or one full run's write costs over a second more.

## Method

One table with the key `(work, at, test)`, once with the index and once without. 150 runs of 9,000 tests are written as
the base (1,350,000 rows; 1,530,000 after the next step). Then 20 more runs of 9,000 tests are written, each in one
transaction, and the median of their times is taken. Then 100 lookups `SELECT work, at FROM timed_tests WHERE test = ?`
of a random test among 9,000 are timed and their mean is taken.

## Result

| | without the index | with the index |
|---|---|---|
| rows | 1,530,000 | 1,530,000 |
| median write of one run of 9,000 tests | 10 ms | 168 ms |
| one lookup by test | 43.89 ms | 0.05 ms |

The lookup is about 880 times faster; a full run's write costs 158 ms more (16 times), which is under the one second the
proposal was to be rejected at. A request of the fast workflow writes a few tests, so its extra cost is a few
milliseconds. The lookup of the real table, with twice the rows, is expected to be about twice the 43.89 ms, past the
5 s bound only where it is joined to the names (a guess, not measured).

## What it does not show

The real store's write, with its other tables and the write-ahead log, was not measured; the engine's own cost of one full
run's write is to be read from its records after the change merges.
