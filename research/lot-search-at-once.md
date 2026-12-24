# A lot's search: judging every earlier commit at once

#1983. When a lot's last commit failed by the lot's own change, the engine halved the commits before it, one run of what
failed at a time. This file keeps what the records said on 12-24 about judging them all at once instead.

Whom it serves: #1983, and whoever later judges the search's speed. Where: `research/`. When it is removed: once the
search judging at once has run in real lots and its own records replace these numbers.

## The question and what rejects the change, stated after a first look at the records

The numbers were read before this criterion was written down, so the reading is exploratory. The change would be
rejected where judging every earlier commit at once did not save at least one step's time for a lot of four, or where its
added jobs were more than 1 in a hundred of the CI's job-minutes.

## The queries

Search time of each failed lot, and the whole time of its round (one row for each round that searched):

```sql
with a as (select t.work, t.asking, t.source, min(tj.created_at) c0,
  max(tj.created_at+coalesce(tj.queued_millis,0)+coalesce(tj.millis,0)) c1, sum(tj.millis)/60000.0 jm, count(*) jobs
  from timed t join timed_jobs tj on tj.work=t.work and tj.at=t.at where t.asking like 'run/%'
  and exists(select 1 from timed s where s.work=t.work and s.asking=t.asking and s.source='search')
  group by t.work,t.asking,t.source)
select work, asking, max(case when source='search' then (c1-c0)/1000 end) search_s,
  max(case when source='search' then jobs end) search_jobs, max(case when source='search' then jm end) search_jobmin,
  (max(c1)-min(c0))/1000 all_s from a group by work, asking
```

Lots by size and outcome:

```sql
select i.project, l.sz, l.outcome, l.steps, count(*) n from (select min(work) work, outcome, steps,
  length(works)-length(replace(works,' ',''))+1 sz from lot_checks group by works, judged, outcome) l
join works w on w.number=l.work join items i on i.number=w.item group by 1,2,3,4
```

Jobs of GitHub's machines running at once, over the last three days:

```sql
with j as (select created_at+coalesce(queued_millis,0) s, created_at+coalesce(queued_millis,0)+millis e
  from timed_jobs where machine='github' and millis is not null
  and created_at > (strftime('%s','now')-3*86400)*1000),
ev as (select s t, 1 d from j union all select e, -1 from j),
c as (select t, sum(d) over (order by t, d rows unbounded preceding) n, lead(t) over (order by t, d) nt from ev)
select case when n>=60 then '60+' when n>=50 then '50-59' when n>=40 then '40-49' else '<40' end b,
  round(sum(nt-t)/60000.0) minutes, max(n) peak from c group by 1
```

## What they gave on 12-24

- Whitefoot, lots of two: 22 of 141 failed, each found in one step. Lots of one: 26 of 348 failed. In the two days
  before 12-24 10:34 UTC: 19 of 116 lots of two failed.
- The 22 searches, in seconds from the first job's creation to the last job's end: 34, 43, 43, 64, 105, 110, 145, 159,
  161, 179, 198, 216, 223, 231, 358, 438, 493, 675, 917, 1197, 1378, 2925. Median 207, mean 468.
- The same 22 rounds took 1730 s on average from the first job to the last, so the search was 27 in a hundred of it.
- A search used 0.5 to 70.9 job-minutes, 10.4 on average, in 2 to 28 jobs.
- A full check of Whitefoot took 908 s on average over 173 rounds of the last three days.
- Jobs on GitHub's machines at once, over the last three days: at most 55; 50 or more for 2 minutes, 40 or more for
  123 minutes. Only the runs the engine reads are counted, so the true number is at least this.
- Search runs were 157 of about 61,600 job-minutes on GitHub's machines in those three days.

## What it gives for a lot of four (an estimate, not measured)

Halving takes two steps; judging the three earlier commits at once takes one, as long as the slowest of three. With a
red rate of 8 in a hundred for each work, 28 in a hundred lots of four fail. Saving one step of 207 s (median) to 468 s
(mean) on those, against a full check of 908 s, shortens the time a lot holds the turn by 6 to 11 in a hundred on
average, and a failed lot's by about a sixth to a quarter. The slowest of three runs is longer than one run, so the real
saving is somewhat smaller. One run more for each failed lot adds well under 1 in a hundred of the job-minutes. A lot
of two has one earlier commit and changes nothing.

## The next lot taking the turn during the search (an estimate, not measured)

The other way considered: give the turn to a lot of works outside the failed one as soon as its full check is red.
Main has not moved, so that lot's commits are the ones that would land. It frees the whole search's share of the time a
lot holds the turn, taken against a full check of 908 s with a search of 207 s (median) to 468 s (mean):

- lots of two, 16 in 100 failing: 4 to 8 in 100;
- lots of four judged at once, 28 in 100 failing, a search of the slowest of three: 6 to 13 in 100.

The works of the failed lot that did not fail are then checked after that lot, about one full check later.

## The time of the two tests of a search on GitHub (measured 12-24, fast runs of this change)

Judging every earlier commit at once adds one judged commit to the two tests that search a red lot of four
(`host::github::tests::lots::a_red_lot_whose_named_check_failed_is_searched_by_fast_runs_of_that_check_alone` and
`..._workflow_failed_unexplained_is_searched_by_that_workflow_alone`). Three readings each, read from `timed_tests`:
225 to 259 ms and 220 to 333 ms. Under their former names, halving, the merged checks' full runs averaged 172 and
207 ms over 307 readings each. The limit for one test is 200 ms, so they are in the nightly group `lot-search`.

The three tests that end a search of a lot of three part way, or send both its steps to main's head, took 420 and 490 ms,
430 and 510 ms, and 350 and 450 ms in two fast runs each, and are in the same group.
