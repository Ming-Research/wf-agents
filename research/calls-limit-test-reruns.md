# Stops at the limit of calls where the calls ran tests (item 1883)

Question: of the stops at the limit of calls since the rule of new requests (item 1183), how many were a cell running
tests on changed code, and how many went round with nothing new; and would judging a run by a changed result, rather
than by changed code, have served as well?

Data: the engine's store on 2026-12-23 (UTC), read through `query`, and a fork of round 1 of run 59 of work 1798.

## Which stops were stops at this limit

A stop is read as in `calls-limit-stops-read.md`: a letting go after a row of runs of the cell that each dealt with
nothing and made a call, one longer than the line. From 2026-12-15 there are fourteen. Five, all on 2026-12-15, are
rows of `query` and `look` (works 1089, 1020, 594, 948 and 954). Nine are rows of `run_tests`:

| work | cell | line | runs in the row |
| --- | --- | --- | --- |
| 766 | I1 | 18 | 56 (its queries, new requests, broke the counted row) |
| 851 | I1 | 20 | 21 (with queries) |
| 1270 | I1 | 18 | 21 |
| 1393 | I1 | 18 | 19 |
| 1584 | I1 | 18 | 19 |
| 1614 | I1 | 18 | 19 |
| 1798 | I1 | 16 | 17 |
| 1842 | I1 | 16 | 17 |
| 1850 | T4 | 7 | 8 |

The cell of each of the nine handed something in after the letting go.

## What the calls ran

The commit and result of a call are the rows of `timed`, `timed_tests` and `timed_jobs` with `asking` =
`call/<halt>`.

- In eight rows, each call that has such a record ran a commit that no earlier call of the row ran, but for one call of
  work 766 and the measurements a call ran beside its tests on the same commit. A few calls have no record.
- The ninth, work 1798, asked nine times over `{"workflows":["tmp-1798-lean.yml"]}`, word for word, and a workflow a
  push starts leaves no such record. The fork, asked for each call and what it gave, says each ran a new commit of
  changed code, and that the first failing proof file moved forward from call to call, but for one call.

So none of the nine was a run going round with nothing new.

## Whether the work's branch moved between the runs

A round of a line that changes only tests keeps the head it began on (`began_on`). In the row of work 1850, the one
row of such a line, each run's round began on the last commit the run before it had tested, so the branch moved
between every two runs. The rounds of the other eight rows keep no such head; that their branches moved is inferred
from the new commit each call ran, and for work 1798 from the fork.

## A changed result in place of changed code

The result the engine could compare without reading free text is which jobs, steps and named tests failed. Counted on
the records above, a run being one that brings nothing where each call's failures equal those of the call before:

| work | line | most runs in a row that would still count |
| --- | --- | --- |
| 766 | 18 | 15 |
| 851 | 20 | 8 |
| 1270 | 18 | 5 |
| 1393 | 18 | 17 |
| 1584 | 18 | 4 |
| 1614 | 18 | 18 |
| 1798 | 16 | 16 |

A proof fails in one step however far it has come, so works 1393, 1614 and 1798 would stand at their lines, a run from
the same stop. Counting a result as new only where no run of the row had it, work 766 reaches 39.

## Limits

- A call with no record is left out of the counts of the second table.
- Whether two commits of a row had the same files was not read: the records hold commit ids.
- No row that went round with nothing new was found, so nothing here shows that either way would stop one. A cell that
  changes its code and fails each time is not stopped by the limit of calls where changed code is progress; its work's
  budget holds it.
