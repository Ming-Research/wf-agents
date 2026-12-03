# How well a line on the sum of the tests' times tells a slower check from the usual spread

Question: would a line worked out from the merged checks' own history on one machine have blocked works wrongly, and how
much slower than usual must the sum of the tests' times be to be told? Reject the proposal of blocking on the sum if,
with no wrong block in the record, only slowdowns far above what the owner calls "the code is wholly slower" are told.

## Data

Read from the engine's records on 2026-11-30 (tables `timed`, `timed_tests`, `moments`): for each work, its latest full
check (the readings of `timed` with source `full` of the same asking and commit), the passed tests' times (the slowest
where two workflows ran a test), the checks with over 3,000 tests, in the order of the time of their reading. 74 checks,
from 2026-11-24 to 2026-11-30 (about seven days). Every job that runs tests ran on the runners labelled 14900k, so the
history is of one machine.

The sum is over the 2,771 tests every one of those checks has, so that tests being added does not move it. The design's
sum is over the tests a check shares with each of the machine's last 20 checks, which is the same kind of set, taken
anew for each check.

The query, run through `query` of the engine:

```sql
with latest as (select work, max(at) at from timed where source='full' group by work),
chk as (select t.work,t.at,t.asking,t.commit_id from timed t join latest l on l.work=t.work and l.at=t.at),
pt as (select c.work, c.at, tt.test, max(tt.millis) ms from chk c
       join timed t2 on t2.work=c.work and t2.source='full' and t2.asking=c.asking and t2.commit_id=c.commit_id
       join timed_tests tt on tt.work=t2.work and tt.at=t2.at where tt.passed=1 group by c.work, c.at, tt.test),
big as (select work, at from pt group by work, at having count(*)>3000),
pt2 as (select pt.* from pt join big b on b.work=pt.work),
stable as (select test from pt2 group by test having count(*)=(select count(*) from big))
select p.work, m.time, count(*) n, sum(p.ms) s
from pt2 p join stable s on s.test=p.test left join moments m on m.work=p.work and m.place=p.at
group by p.work order by m.time
```

## What the records say

- The sum is 305,690 to 1,033,367 ms, median 502,127 ms, coefficient of variation 0.22. The median of the first ten
  checks is 576,660 ms and of the rest 489,351 ms; the 10th and 90th percentile of the rest are 374,149 and 595,884 ms.
  The same spread shows in the mean of each test's time over its own mean (0.57 to 1.63): it is a spread of the whole
  check, not of a few tests. The job `test 2 of 3` took 35 s in one check and 119 s in another.
- A history is judged from 19 checks, so the first 19 checks are not judged and 55 are. The readings of the script
  `research/merge-check-time-by-machine.py`: a check past a line, and a check and the one after it both past it. A line
  is the median of the 20 checks before (or all before, while there are fewer), times a ratio, or above the median by a
  number of the history's own spread (the median absolute deviation, as a standard deviation).

| rule (20 checks before) | wrong blocks | told at 1.3 times | at 1.5 times | at 2 times |
|---|---|---|---|---|
| one check, median x 1.5 | 2 of 55 | 18 % | 53 % | 93 % |
| one check, median x 1.7 | 0 of 55 | 7 % | 24 % | 85 % |
| one check, median + 5 spreads | 0 of 55 | 4 % | 16 % | 65 % |
| two in a row, median x 1.3 | 0 of 54 | 26 % | 72 % | 100 % |
| two in a row, median x 1.5 | 0 of 54 | 4 % | 26 % | 85 % |

- The largest check of the record, the 7th, is 1,033,367 ms: 1.74 times the median of the six before it and 2.06 times
  the median of all 74. The next check took 551,989 ms, so it is the load, not the code. It is among the first 19, which
  are not judged, so the table's 0 wrong blocks does not count it. Where it stood after 19 checks, the line of 1.7 times
  would have blocked it; a window of 10 checks blocks one of 55. One check in 74, about one in seven days, is such a
  load alone, and cannot be told from a code that is twice as slow.
- The old line of `crate::history::line` (twice the largest minus the median) is 1,564,607 ms on this series, 3.1 times
  the median, and tells nothing under about 3 times; the owner rejected it.

## Reading

With no wrong block among those judged, one check tells only a slowdown of about 2 times; at 1.5 times it tells about a
quarter and at 1.3 times one in fourteen. Two checks in a row both past the line tell 1.5 times about three in four with
no wrong block, but the second check of the record is of another work, not the same work's check run again: the records
hold no rerun of one check, so how close two runs of one commit are to each other is not measured, and that table is the
better case.

The spread is a property of eight runners sharing the processor, which the owner said is the cause. A line taken from
it is wide by the same amount.

## What building the machines' suites costs

Measured on 2026-11-30 in the fast workflow's runner, in the test profile (not the release one the engine runs): 80
merged checks of 4,000 tests each on one machine, the scale of the record. Building the checks alone took 0.235 s;
building them and the suites once took 0.327 s, and building them and the suites ten times 1.095 s. The suites of one
history cost about 0.09 s (0.092 s from the first pair, 0.086 s from the second). The engine's own cells ask for them in
every round, so the driver keeps them with the merged checks of the project and builds them again only where a work
merged or the number of values changed, which is once for each merge.
