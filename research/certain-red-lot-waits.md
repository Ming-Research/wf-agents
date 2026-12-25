# How long a failed lot waits after its first red workflow

Question: when a full workflow of a lot's last commit has failed, how long does the engine still wait for the other full
workflows, and how often does another of them fail too. Read from one installation's records on 2026-12-24 with `query`.

Method: the lots that came out `failed` (`lot_checks`), the latest run of each full workflow on the judged commit
(`timed`, `timed_jobs`). "After the first red" is from the end of the first red workflow's run to the end of the last
run. It bounds what starting the search early can save: a failed test is still run again on the commit and on main
before it is certain.

| project | red workflows | proof.yml red | lots | over 1 min after the first red | over 5 min | mean s | most s |
|---|---|---|---|---|---|---|---|
| Whitefoot | 1 | no | 10 | 5 | 5 | 372 | 978 |
| Whitefoot | 1 | yes | 44 | 9 | 2 | 49 | 689 |
| Whitefoot | 2 | yes | 1 | 1 | 1 | 676 | 676 |
| Whitefoot | 5 | yes | 1 | 1 | 1 | 622 | 622 |
| wf-agents | 1 | - | 73 | 0 | 0 | 0 | 0 |

A further 5 Whitefoot and 18 wf-agents failed lots had no red full workflow. So of the 12 lots where a workflow other
than proof.yml failed, proof.yml failed too in 2.

The lot of commit edd97d7a, checked from 02:08 UTC on 12-25: sanitizers.yml failed at 02:14, gate.yml at 02:15,
sanitizers.yml run again at 02:20, and proof.yml ended, failed too, at 02:41.

```sql
with red as (select distinct l.judged, i.project from lot_checks l join works w on w.number=l.work
             join items i on i.number=w.item where l.outcome='failed'),
runs as (select red.judged, red.project, t.workflow, max(t.again) again from red
         join timed t on t.commit_id=red.judged and t.source='full' group by red.judged, t.workflow),
j as (select r.judged, r.project, r.workflow, tj.created_at c,
             tj.created_at+coalesce(tj.queued_millis,0)+tj.millis e, tj.passed p
      from runs r join timed t on t.commit_id=r.judged and t.source='full' and t.workflow=r.workflow
                  and t.again=r.again
      join timed_jobs tj on tj.work=t.work and tj.at=t.at),
per as (select judged, project, workflow, min(c) c, max(e) e, sum(p=0) f from j group by judged, workflow),
lot as (select judged, project, min(c) start, max(e) stop, min(case when f>0 then e end) firstred,
               sum(f>0) reds, max(f>0 and workflow='proof.yml') proofred from per group by judged)
select project, reds, proofred, count(*) lots, sum((stop-firstred)/1000>60), sum((stop-firstred)/1000>300),
       avg((stop-firstred)/1000), max((stop-firstred)/1000) from lot group by project, reds, proofred
```
