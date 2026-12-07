# What a CI machine's usual wait for a runner is, per job and per hour

Whom it serves: decision `a-ci-machines-load-is-judged-from-the-engines-own-waits-and-jobs`, whose choice of the history a
queue is judged by rests on it, and whoever next changes how a run's wait for a runner is judged. It is kept until a
later reading of the same tables replaces it.

Each claim says how it is known: (read) from the engine's own records on 2026-12-06 by the query given. The numbers are
that day's data, not a measurement of the new rule; the line of the new rule is worked out by hand from them, and is the
expected value a test of the rule must reproduce, not an output of code.

## The question

The engine said 11 times on 2026-12-06 that runs waited for a runner of the machine `14900k` past a line of 2 s
(observations 2345 to 2403, read from `observations`), and the architect found each time that nothing was wrong. Is a
line drawn from every job's wait the right measure of what is usual to alarm on?

## What the jobs' waits are (read)

```sql
SELECT queued_millis, count(*) FROM timed_jobs
WHERE machine = '14900k' AND queued_millis IS NOT NULL GROUP BY queued_millis
```

927 jobs on `14900k`, created in 25 separate hours. 888 (95.8%) waited 2 s or less (224 for 1 s, 664 for 2 s); 13 waited 3 s
to 8 s; 26 waited 19 s or more, of which 19 a minute or more, up to 434 s. GitHub stamps whole seconds. The line of the
rule (past the largest left once the top one in twenty is set aside, by as much as that is past the median) is
2 x 2 s - 2 s = 2 s: 47 values are set aside and 8 of them are 2 s. Ten of the 11
observations were of waits of 2 s, 2 s, 3 s, 5 s, 5 s, 7 s, 7 s, 8 s, 8 s and 9 s, and one of 41 s (observation 2370, 8
runs of one work waiting together). The text of each said the engine had not listed the
machine's runners.

`github` held 444 jobs from 10 hours, waits 2 s to 6 s, so it is not judged (fewer than 19 hours).

## What each hour's worst wait is (read)

```sql
SELECT created_at/3600000 AS hour, max(queued_millis) FROM timed_jobs
WHERE machine = '14900k' AND queued_millis IS NOT NULL AND created_at IS NOT NULL GROUP BY hour
```

25 hours: 14 with a worst wait of 2 s, 3 of 3 s, one of 5 s, one of 8 s, two of 67 s, and 86 s, 118 s, 361 s and 434 s
once each. Median 2 s; the top one in twenty of 25 values is two values (434 s, 361 s) set aside; the largest left is
118 s; the line is 2 x 118 s - 2 s = 234 s.

## What follows

- A history of every job's wait is the dispatch latency of GitHub (96% of the jobs, 1 s to 2 s, a spread of one stamp) with
  a tail of rare long waits. The line sets the top 5% aside and lands inside the mass, at the median, so that any wait
  of 2 s past a stamp alarms: 39 of the 927 jobs (4.2%) waited more than the line, one in every 24 jobs.
- A history of each hour's worst wait is one value for each occasion, which is what a run's wait is a case of. Its line,
  234 s, is past all ten waits of 9 s or less that were no fault, and past the 41 s as well: in 6 of 25 hours (24%) a job of
  this machine waited a minute or more, so 41 s is within what the machine has often met. A wait of 4 min or more is past
  it, and one that grows without end (no runner online, or every one busy for good) is past it however long the history.
- A machine whose every hour's worst is 2 s has the line 2 s; GitHub's stamps and the engine's own clock differ by up to
  1 s without a longer wait, so a wait is past the line only where it is more than 1 s past it.

## What would show the rule wrong

A wait that was a fault, a runner gone or a machine held for good, said later than the architect needed it because the
line stood at minutes. The rule is then to be looked at again with the stored `timed_jobs` of that machine.
