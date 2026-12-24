# Landing the works before a failed lot's first red work: what the records hold

#1989. A lot that fails sends back its first red work and checks every other work again, the works before it too. This
file keeps what the records said on 12-24 about letting those land instead. Nothing was run or measured for it.

Whom it serves: #1989, and whoever later judges what it saved. Where: `research/`. When it is removed: once real lots
have landed this way and their own records replace these numbers.

## The query

One row for each failed verdict of a lot of more than one, with each run of that round of the check, its seconds from
the first job's creation to the last job's end, and for a search step the commit it ran on:

```sql
with v as (select l.work, l.run, l.works, l.red from lot_checks l
  where l.outcome='failed' and l.commit_id=l.judged and instr(l.works,' ')>0),
r as (select v.*, t.source, t.workflow, t.commit_id cm, min(j.created_at) c0,
  max(j.created_at+coalesce(j.queued_millis,0)+coalesce(j.millis,0)) c1
  from v join timed t on t.work=v.work and t.asking like 'run/'||v.run||'/%'
  join timed_jobs j on j.work=t.work and j.at=t.at group by v.work, v.run, t.reading)
select work, run, works, red,
  group_concat(source||':'||workflow||':'||((c1-c0)/1000)||case when source='search' then ':'||substr(cm,1,8) else '' end, ' ')
from r group by work, run
```

## What it gave on 12-24

All lots of more than one are Whitefoot's: 150 verdicts, 17 of them failed with works before the red one.

| What the search ran | Lots | Red work of each |
|---|---|---|
| A whole full workflow, `proof.yml` in every one | 10 | W1959, W1935, W1871, W1943, W1650, W1710, W1617, W1166, W1631, W1417 |
| Tests or checks by name, in the fast workflow | 7 | W1944, W1827, W1836, W159, W1093, W1704, W1528 |

In the first group, 13 works stood before the red one (W1959: 2, W1935: 3, each other: 1). The longest of the other
full workflows on the lot's last commit took 209, 214, 362, 362, 370, 381, 387, 397, 477 and 485 s: median 376 s.
`proof.yml` on the lot's last commit, where it failed, took 380 to 1598 s: median 884 s.

The lot of 12-24 (W1962, W1954, W1959, W1881): `proof.yml` passed on W1954's commit `81d7280c`, which holds W1962's,
in 1790 s (run 51609504196) and failed on W1959's in 1757 s. The other full workflows had taken at most 477 s.
