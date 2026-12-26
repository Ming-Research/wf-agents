# Running the slowest check on a lot's earlier commits as its check begins

#2099. A lot that fails is searched only after its last commit has failed. This file keeps what a replay of the engine's
records of Whitefoot said on 12-26 about starting the runs on the earlier commits with the check of the last. Nothing
was run or measured for it.

Whom it serves: #2099, and whoever later judges what it saved. Where: `research/`. When it is removed: once real lots
have run this way and what they saved has been judged from their records.

## Data

Lot verdicts and the CI runs of the checks, Whitefoot, from about 12-24 00:00 to 12-26 02:23 UTC (times below are
`(ms - 1798000000000) / 1000`):

```sql
-- one row a verdict on a lot; `commit_id` of the other rows gives each earlier work's commit
select l.work, l.run, l.works, l.outcome, l.red, l.steps, l.judged, l.commit_id from lot_checks l
join works w on w.number = l.work join items i on i.number = w.item where i.project = 'Whitefoot'

-- one row a run of a check or of a search step
select t.work, t.asking, t.source, t.workflow, t.again, t.commit_id, min(j.created_at),
  max(j.created_at + coalesce(j.queued_millis, 0) + coalesce(j.millis, 0)), count(*), sum(j.millis) / 60000,
  sum(j.passed = 0)
from timed t join timed_jobs j on j.work = t.work and j.at = t.at
join works w on w.number = t.work join items i on i.number = w.item
where i.project = 'Whitefoot' and t.source in ('full', 'search') group by t.reading
```

Jobs on GitHub's machines at once, and their waits for a runner, from 12-25 01:24, every project:

```sql
with j as (select created_at + coalesce(queued_millis, 0) s, created_at + coalesce(queued_millis, 0) + millis e
  from timed_jobs where machine = 'github' and millis > 0 and created_at > 1798161880000),
ev as (select s t, 1 d from j union all select e, -1 from j),
c as (select t, sum(d) over (order by t, d rows unbounded preceding) n, lead(t) over (order by t, d) nt from ev)
select (n / 10) * 10, sum(nt - t) / 60000.0, max(n) from c group by 1

select queued_millis > 60000, count(*), max(queued_millis), avg(queued_millis) from timed_jobs
where created_at > 1798161880000 and machine = 'github' group by 1
```

## The replay

The 25 failed lots of more than one work whose last commit failed `proof.yml` and were searched by it. For each, F is
the time `proof.yml` took on the last commit (its rerun included), each earlier commit's time is that of its search
runs, and the search's answer is known as soon as it is settled, as the engine ends it today. A run started with the
check takes as long as the search's run did. A commit the old halving search never ran is taken to take the longest of
the lot's others (8 commits). The rest of the full workflows (C) is the longest of the other workflows on the last
commit, run only where works land before the red one (15 lots).

The share is of all check time of the period, 145,009 s: 56 passed lots as they ran, and for each failed lot F, its
search and C. The other 7 failed lots failed by tests run by name or by another check, and count as they ran.

"Failures at the second work or later" stands for what is left once the check of a waiting work (#2005, mended by #2098)
sends back works that fail alone. It drops every lot whose first work failed. It is not exact either way: some later
works fail alone too, and the check of a waiting work finds only some of those that do (2 of 4 in
`research/queued-works-against-new-main.md`).

A second rough figure for the first row takes that share itself: if half the failures are of works that fail alone, half
of 18.2%, about 9%, is left.

| Change | Saved, all failed lots | Saved, failures at the second work or later |
|---|---|---|
| `proof.yml` on every earlier commit | 26,408 s, 18.2% | 14,973 s, 11.3% |
| only on the commit before the last | 9.7% | 5.5% |
| only on the middle earlier commit | 6.2% | 1.8% |
| the rest of the workflows on every earlier commit as the search begins, alone | 4.8% | 5.2% |
| the same, after `proof.yml` on every earlier commit | 0.8% | 0.9% |

The lot of 12-26 (#1882, #1916, #1855): `proof.yml` failed on the last commit after 1,235 s and its search took 1,078 s
more, which a run started with the check would have saved. The other workflows then took 508 s.

## Cost and room

- Over 94 lots, `proof.yml` on every earlier commit adds about 4,074 job-minutes to 11,742 counted for the checks and
  searches (35%); on the commit before the last alone, about 1,934. A run costs a few job-minutes where no Lean changed
  and about 100 to 130 where it is built.
- A run of `proof.yml` is 2 to 12 jobs, at most 8 of them at once (its parts), so a lot of four adds at most about 36
  jobs and 24 at once; the commit before the last alone, at most 8 at once.
- From 12-25 01:24, of about 25 hours with jobs running, 40 or more ran for 143 minutes, 60 or more for 36, 70 or more
  for 9, at most 83. One job of 6,736 waited more than 60 s for a runner; the rest 2.8 s on average.
- The engine counts only the runs it reads, not early runs, pull requests' or nightly ones. The overseer saw about 100
  jobs often on 12-26, against the limit of 120.
- The checks of waiting works hardly ran in the period (#2098). Whitefoot declares `precheck_most = 8`, and such a check
  builds on one machine, so they add at most about 8 jobs at once. Estimate: 100 running, 8 of these checks and 24 of
  the new jobs are 132, past the limit; with the commit before the last alone, 116. It takes several earlier commits
  building Lean at once on top of a busy moment.
- What the runs cost is not in the engine's records: a cancelled run is not read, and nor is an early run of a lot that
  passed, since only a search reads it. The records will show what was saved, not most of what was spent.
