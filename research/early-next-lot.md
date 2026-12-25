# Starting the next lot's slowest check early

For decision the-next-lots-slowest-checks-start-early. An estimate made on 2026-12-24 from the engine's records of
Whitefoot; nothing was run for it. It stays while the design tree cites it.

## Question

Whitefoot's lots wait mainly for `proof.yml`. Its job builds from a saved build of the same `proof/` tree where one
exists, and then takes 143 s instead of about 910 s on average (W1982, `conclusion`). How much check time would a run of
`proof.yml` started on the next lot, as the lot before it is given the turn, save?

## Data

The runs of `proof.yml` and `gate.yml` in the full checks, each with its lot:

```sql
WITH r AS (
  SELECT t.reading, t.work, t.commit_id, t.workflow, t.again, min(j.created_at) s,
         max(j.created_at + coalesce(j.queued_millis, 0) + j.millis) e
  FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at
  JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
  WHERE i.project = 'Whitefoot' AND t.source = 'full' AND t.workflow IN ('proof.yml', 'gate.yml')
    AND j.created_at > 1797811200000
  GROUP BY t.reading)
SELECT work, commit_id, group_concat(workflow || ':' || again || ':' || ((e - s) / 1000), ' '),
       min(s) / 1000, max(e) / 1000,
       (SELECT works || '|' || outcome FROM lot_checks l WHERE l.judged = r.commit_id LIMIT 1)
FROM r GROUP BY commit_id, work ORDER BY s
```

When each work of a lot came to be ready for its check, against when the check began:

```sql
WITH c AS (
  SELECT l.work, l.works, l.outcome, l.judged,
         (SELECT min(s.at) FROM started s WHERE s.work = l.work AND s.run = l.run) sat
  FROM lot_checks l JOIN works w ON w.number = l.work JOIN items i ON i.number = w.item
  JOIN moments x ON x.work = l.work AND x.place = l.at
  WHERE i.project = 'Whitefoot' AND x.time > 1797936000000)
SELECT work, works, outcome, judged,
       (SELECT max(time) / 1000 FROM moments m WHERE m.work = c.work AND m.place <= c.sat) started,
       (SELECT max(time) / 1000 FROM moments m WHERE m.work = c.work AND m.place <=
          (SELECT max(f.at) FROM finished f WHERE f.work = c.work AND f.at < c.sat)) ready
FROM c ORDER BY started
```

127 lot checks over about 49 hours. The median of `proof.yml` was 934 s and of `gate.yml` 398 s.

## Replay

The lots were replayed in order, an early run taking as long as the real run did, and saving the run's time down to the
gate's where it applies: the same works, and main moved only by the lot before. Two ways of choosing when to start:

| Started | Check time saved, early run 1.0 / 1.25 / 1.5 times as long as the real one |
|---|---|
| Once, as the lot before takes the turn | 9.2% / 8.2% / 6.2% |
| Again on each later arrival | 14.8% / 9.9% / 3.7% |

Started once, 18 early runs applied; started on each arrival, 43 did, but it starts several runs a lot and its saving
falls faster as the early run takes longer. Each applying run saved about 581 s on average. The plan starts once.

Taking the early run's verdict instead of running the check's own would save 589 s against 581 s, and would judge a
merge by a run made on a commit that never lands, so the check keeps its own run.

## Limits

The replay assumes that a hit leaves `proof.yml` at about the gate's time, that runners are free for the extra job, and
that lots arrive as they did. None of these was measured. The saving is compared after the change from the same records.

Two things above read low or high. `ready` is the last run that finished before the check, which also counts the
engine's own look at whether the work merges, made again as main moves; a work that had long waited then reads as come
late. And an early run does not take as long as the real run did: it also builds the lot before's changes again.
`research/early-run-after-build.md` replays later records without either.
