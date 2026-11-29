# How long the messages and the blocks they hold are

What was measured: how long the content of the blocks is, and how long the messages are that rounds were given, in the
records of the installation, so that the bounds on a test's output and on a block's content in a message rest on data.
The queries are read-only `query` requests; every figure is of the records as they stood when the research ran, and
characters are SQLite's `length` of the text.

## The records, not the item, give the size of W377's message

```sql
SELECT work, run, round, given FROM measured WHERE given > 150000 ORDER BY given DESC LIMIT 20
```

The longest message of 10,642 rounds is W377 run 115 (cell I1, begun because `check` changed from version 668):
3,630,093 characters, with `added` 0. The next longest is 609,453 (W55, I1), then 557,397 (W553, T2), 470,186 (W363, I1)
and 468,479 (W55, I1). So the one outlier is six times the next, and the rest end at about 0.6 million.

## How many messages are long, by cell

```sql
SELECT s.cell, COUNT(*), MAX(m.given), SUM(m.given > 100000), SUM(m.given > 200000)
FROM measured m JOIN started s ON s.work = m.work AND s.run = m.run WHERE m.given IS NOT NULL GROUP BY s.cell
```

Of 10,642 rounds: 201 are over 100,000 characters, 30 over 200,000, 6 over 400,000, 1 over 1,000,000. By cell, the
over-200,000 rounds are I1 (11 of 4,623), T2 (17 of 837) and T1 (2 of 781); no other cell has one.

## What the long messages hold

`filled` of W553 run 182 (557,397 characters, T2) lists `test_times` once and `test_runs` in dozens of versions, each
`Whole`; W363 run 178 (470,186, I1) the same. A cell that is given a datum as all its versions (`all`) gets every
version the session lacks, so its message is the sum of them: no one version is long.

## How long one version of a block is

`length(content)` of the engineer line's blocks, by block or group of blocks:

| blocks | versions | longest | average |
| --- | --- | --- | --- |
| `test_runs` | 1,846 | 60,381 | 3,743 |
| `check`, works 200 to 299 | 38 | 11,169 | 2,342 |
| `check`, works 150 to 199 | 8 | 32,465 | |
| `check`, works 500 and later | 9 | 10,653 | 5,634 |
| `test_times`, `asked`, `dependencies`, the questions, `tests`, `checked`, `merged`, `start`, `place`, `title` | | 45,810 | 1,035 |
| `background`, plans, `acceptance`, `evidence`, `decisions`, `found` | | 27,715 | 3,917 |
| the reviews, `better_found`, `testing`, `plan_doubts`, `tree_entries` | | 20,773 | 1,677 |
| `code` | 479 | 15,322 | 3,837 |
| `tree_edits` and its kind | | 16,741 | |
| the words blocks, the answers, the handed-in and choice blocks | | 2,692 | |

Every block of the engineer line is at most 60,381 characters long but `check`. Of the `check` versions, those of works
150 to 199, 200 to 299, 377 to 399 and 500 and later were read (the longest 32,465); each of the ranges works 0 to 49, 50
to 59, 60 to 99, 100 to 149 and 300 to 376 holds a version `query` cannot read at all, because a stored value over
64 KiB fails to load (`string or blob too big`, from `Limits::FIXED.max_value_bytes`), even for `substr(content, 1, 1)`.
So at least five `check` versions besides W377's are over 64 KiB, and W377's (versions 668 and 853) cannot be read either.
`conclusion` of the study line (14 versions) has a version over 64 KiB as well; `concluded` (longest 23) and `delivered`
(longest 90) do not.

## What it means for the bounds

- Every version of every other block is at most 60,381 characters, and the `check` versions that can be read at most
  32,465. A bound of 64,000 bytes on one version's content cuts none of them, and cuts only a `check` that is over what
  `query` can read whole, W377's among them.
- A bound on one version does not bound the sum of the versions of a datum given as `all`. The sums of `test_runs` per
  work, largest first: W553 546,864 characters in 77 versions (longest 30,180), W413 487,422 in 90, W363 448,200 in 58,
  W238 401,522 in 94, W525 366,398 in 45, W387 355,472 in 51; the model took each message that held them.
- A test's own output: no check version that can be read is over 32,465 characters, with its jobs and every other test,
  so one test's output is shorter than that; the per-test sizes cannot be read out of the check, which holds the tests
  in one text.
