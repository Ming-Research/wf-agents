# How well a line on the sum of the tests' times tells a slower check from the usual spread

Question: would a line worked out from the merged checks' own history on one machine have blocked works wrongly, and how
much slower than usual must the sum of the tests' times be to be told? Reject the proposal of blocking on the sum if,
with no wrong block in the record, only slowdowns far above what the owner calls "the code is wholly slower" are told.

## Data

Read from the engine's records on 2026-11-30 (tables `timed`, `timed_tests`, `moments`): for each work, its latest full
check (the readings of `timed` with source `full` of the same asking and commit), the passed tests' times (the slowest
where two workflows ran a test), the checks with over 3,000 tests, in the order of the time of their reading. 74 checks,
from 2026-11-24 on. Every job that runs tests ran on the runners labelled 14900k, so the history is of one machine.

The sum is over the 2,771 tests every one of those checks has, so that tests being added does not move it. That is a
stand-in for the design's sum over the tests main has, which the line is meant to judge by each test's own history
instead (the plan says how).

## What the records say

- The sum is 305,690 to 1,033,367 ms, median 502,127 ms, coefficient of variation 0.22. The median of the first ten
  checks is 576,660 ms and of the rest 489,351 ms; the 10th and 90th percentile of the rest are 374,149 and 595,884 ms.
  The same spread shows in the mean of each test's time over its own mean (0.57 to 1.63): it is a spread of the whole
  check, not of a few tests. The job `test 2 of 3` took 35 s in one check and 119 s in another.
- The two ways of reading it are in `research/merge-check-time-by-machine.py`: a check past a line, and a check and the
  one after it both past it. A line is the median of the 20 checks before, times a ratio, or above the median by a number
  of the history's own spread (the median absolute deviation, as a standard deviation).

| rule (20 checks before) | wrong blocks | told at 1.3 times | at 1.5 times | at 2 times |
|---|---|---|---|---|
| one check, median x 1.5 | 2 of 54 | 19 % | 54 % | 93 % |
| one check, median x 1.7 | 0 of 54 | 7 % | 24 % | 87 % |
| one check, median + 5 spreads | 0 of 54 | 4 % | 17 % | 67 % |
| two in a row, median x 1.3 | 0 of 53 | 26 % | 74 % | 100 % |
| two in a row, median x 1.5 | 0 of 53 | 4 % | 26 % | 85 % |
| two in a row, median + 3 spreads | 0 of 53 | 4 % | 28 % | 94 % |

Old line of `crate::history::line` (twice the largest minus the median) on this series: 1,564,000 ms, 3.1 times the median,
which tells nothing under about 3 times; the owner rejected it.

## Reading

With no wrong block, one check tells only a slowdown of about 2 times; at 1.5 times it tells about half and at 1.3 times
about one in five. Two checks in a row both past the line tell 1.5 times three times in four with no wrong block, but the
second check of the record is of another work, not the same work's check run again: the records hold no rerun of one
check, so how close two runs of one commit are to each other is not measured, and this table is the better case.

The spread is a property of eight runners sharing the processor, which the owner said is the cause. A line taken from
it is wide by the same amount.
