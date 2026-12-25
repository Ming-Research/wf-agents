# Starting the next lot's early run once the lot before has saved its build

For item #2019, about decision the-next-lots-slowest-checks-start-early. A replay of Whitefoot's records made on
2026-12-25; nothing was run for it. It was not given a criterion before it was run, so it is exploratory. It stays while
`research/early-next-lot.md` points to it.

## Question

Whitefoot's `proof.yml` saves its build as its job ends, so an early run started as the lot before takes the turn builds
that lot's changes again. Would starting it later make the checks shorter? Three rules:

- `now`: start as the lot before takes the turn (what the engine does).
- `always`: start once the lot before has its build saved.
- `own`: wait only for the lot before's own early run, where it has one still running.

## Data

209 lots. The three queries, whose results `early-run-after-build.py` reads in this order. Since when a work waited for
the turn is the engine's own reading (`kept_time.turn`), which the engine's look at whether a work merges does not
break. A work not yet ended has no such row; 12 of 299 had none.

```sql
SELECT group_concat(k.work||'='||k.turn, ';') AS v FROM kept_time k
WHERE k.at=(SELECT max(at) FROM kept_time x WHERE x.work=k.work) AND k.work IN (
  SELECT l.work FROM lot_checks l JOIN moments m ON m.work=l.work AND m.place=l.at JOIN works w ON w.number=l.work
  JOIN items i ON i.number=w.item WHERE i.project='Whitefoot' AND m.time>1797811200000 AND m.time<=LAST)
GROUP BY k.work/40
```

```sql
WITH c AS (SELECT l.work, l.works, l.outcome, substr(l.judged,1,12) j, m.time, row_number() OVER (ORDER BY m.time) n
  FROM lot_checks l JOIN works w ON w.number=l.work JOIN items i ON i.number=w.item
  JOIN moments m ON m.work=l.work AND m.place=(SELECT max(place) FROM moments x WHERE x.work=l.work AND x.place<=l.at)
  WHERE i.project='Whitefoot' AND m.time>1797811200000 AND m.time<=LAST)
SELECT group_concat(work||','||works||','||outcome||','||j||','||time, ';') AS v FROM c GROUP BY n/100
```

```sql
WITH r AS (SELECT substr(t.commit_id,1,12) c, t.workflow f, min(j.created_at) s,
    max(j.created_at+coalesce(j.queued_millis,0)+j.millis) e,
    max(CASE WHEN j.name='Lean model and proofs' THEN j.millis END) lean
  FROM timed t JOIN timed_jobs j ON j.work=t.work AND j.at=t.at JOIN works w ON w.number=t.work
  JOIN items i ON i.number=w.item
  WHERE i.project='Whitefoot' AND t.source='full' AND j.created_at>1797811200000 AND j.millis IS NOT NULL
  GROUP BY t.reading),
p AS (SELECT c, min(s) s, max(CASE WHEN f='proof.yml' THEN e END) pe, max(CASE WHEN f='proof.yml' THEN lean END) lean,
    max(CASE WHEN f<>'proof.yml' THEN e END) oe, row_number() OVER (ORDER BY min(s)) n FROM r GROUP BY c)
SELECT group_concat(c||','||s||','||coalesce(pe,0)||','||coalesce(lean,0)||','||coalesce(oe,0), ';') AS v
FROM p GROUP BY n/100
```

`LAST` is the time of the newest lot read, 1798176362252. A work that ends after the replay gains its row, so a later run
may differ slightly.

## Replay

An early run is of the next lot where the lot before passed and the works waiting as it took the turn, the longest first,
up to `lot_most`, are the first works of the next lot. That held for 34 of the 209 lots, 13 of them straight after a lot
for which it held too. Each lot is replayed against its recorded times. An early run that builds the lot before's changes
again takes as long as the slower of the two recorded `proof.yml` runs (their changes overlap wholly) or as long as both
less one exact build (they share nothing). The truth lies between.

Two simplifications. An early run of only the first works of the next lot (4 of the 34) is replayed as if it held the
whole lot, so that lot's own check takes one exact build and the other works are not built; this reads the saving high.
And a lot whose recorded Lean job took at most 1.5 times an exact build (215 s) is taken to build nothing of the model:
no early run is replayed for it, and one after it does not build its changes again.

| Rule | Check time saved against no early run | The check waits for the early run, mean over all lots |
|---|---|---|
| `now` | 0.4% to 6.0% | 38 to 124 s |
| `always` | -0.9% (slower than no early run) | 139 s |
| `own` | 0.8% to 6.0% | 42 to 119 s |

Without those 4 lots, so that they save nothing, the script's second report gives 0.4% to 5.5% for `now`, -0.8% for
`always` and 0.7% to 5.4% for `own`.

The mean check was 1,111 s. `always` loses because, where the lot before had no early run, its build is saved only as
its own `proof.yml` ends, shortly before it lands: the early run then starts too late and the next check waits for it.
`own` against `now` is between 0.1% worse and 0.3% better, at most about 4 s a lot.

A lot that fails leaves no early run for the next one, under every rule.

## Limits

One project, about 100 hours, before any early run or check before a turn ran. `proof.yml` on an exact build is taken as
143 s (item #1985) and the start as 30 s after the turn; neither was measured here. Later lots do not shift in time with
what an earlier one saved. With checks before a turn (decision a-waiting-work-is-checked-on-top-of-the-lot-being-checked)
the engine leaves more early runs out; that is not replayed.
