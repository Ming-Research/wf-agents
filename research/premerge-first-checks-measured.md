# What running the static and proof checks first would cost and save before Whitefoot's merges

Item 884 asks the check before a merge to run a project's declared fast checks (Whitefoot's `static` and `proof`)
on the commit to land before its full workflows. This records what the engine's store said of Whitefoot's checks
on 2026-12-08, which the choice between running those checks before the full workflows and beside them rests on.
Every number is a measurement on that day, read by the queries below from the engine's records (`timed`,
`timed_jobs`).

## Question

How often is a check before Whitefoot's merges red in `static` or `proof`, and how long do those checks take in
the fast workflow, against the full workflows? With `p` the share of check rounds red in them, `f` the fast run's
time and `F` the full workflows' time, running the fast checks first makes a round take about `f + (1 - p) F`,
against `F` now. Running them beside the full workflows and cancelling those when they are red makes it about
`p f + (1 - p) F`, and cuts a red round's full workflows short after about `f`.

## Results

| What | Value |
|---|---|
| Rounds of the check before a merge, Whitefoot, every one the store holds (first runs, not runs again) | 242 |
| Rounds with a red job | 39 (16%) |
| Rounds with a red `static (…)` or `Lean model and proofs` job | 21 (8.7%) |
| Of those, rounds with another red job too, not a job that sums up the others (`Gate on both platforms`, `Test results`) | 3 |
| Full workflows of one round, first job created to last job ended, the latest 120 works' rounds | n = 26, mean 448 s, min 348 s, max 508 s |
| Fast runs that ran `static` and `proof` and no tests, first job created to last job ended | n = 14, median 111 s, min 83 s, max 182 s |

So, measured on these rounds: running the fast checks first adds about 111 s to each round that passes,
from about 448 s to about 559 s (+25%), and about +16% over all rounds. Running them beside the full workflows
changes no round that passes, and cuts the 8.7% of rounds red in them short after about 111 s.

The job names also show that Whitefoot's full workflows name no job `static` or `proof`: they name them
`static (ubuntu-24.04) of <commit>` and `Lean model and proofs`, and `named_check` is 0 for every job of
Whitefoot's full workflows the store holds. The engine cannot tell from a job's name that a job of the full
workflows runs one of the fast workflow's checks.

## Queries

```sql
-- The rounds, and which were red in static or proof.
WITH r AS (
  SELECT t.work, t.asking,
    max(CASE WHEN j.passed = 0 THEN 1 ELSE 0 END) AS red,
    max(CASE WHEN j.passed = 0 AND (j.name LIKE 'static%' OR j.name LIKE 'Lean model%') THEN 1 ELSE 0 END) AS first_red,
    max(CASE WHEN j.passed = 0 AND NOT (j.name LIKE 'static%' OR j.name LIKE 'Lean model%'
      OR j.name LIKE 'Gate on%' OR j.name = 'Test results') THEN 1 ELSE 0 END) AS other_red
  FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at
  JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
  WHERE i.project = 'Whitefoot' AND t.source = 'full' AND (t.again IS NULL OR t.again = 0)
  GROUP BY t.work, t.asking)
SELECT count(*), sum(red), sum(first_red), sum(first_red AND other_red) FROM r;

-- The full workflows' time of each round.
WITH runs AS (
  SELECT t.work, t.asking,
    max(j.created_at + coalesce(j.queued_millis, 0) + coalesce(j.millis, 0)) AS ended, min(j.created_at) AS began
  FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at
  JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
  WHERE i.project = 'Whitefoot' AND t.source = 'full' AND (t.again IS NULL OR t.again = 0)
    AND t.work > (SELECT max(number) FROM works) - 120
  GROUP BY t.work, t.at)
SELECT count(*), min(s), avg(s), max(s)
FROM (SELECT (max(ended) - min(began)) / 1000 AS s FROM runs GROUP BY work, asking);

-- The fast runs that ran static and proof (those whose jobs list no `tests` were taken).
WITH runs AS (
  SELECT t.work, t.at,
    (max(j.created_at + coalesce(j.queued_millis, 0) + coalesce(j.millis, 0)) - min(j.created_at)) / 1000 AS wall_s,
    group_concat(j.name, ' ') AS jobs
  FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at
  JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
  WHERE i.project = 'Whitefoot' AND t.source = 'fast' AND t.work > (SELECT max(number) FROM works) - 120
  GROUP BY t.work, t.at)
SELECT wall_s, jobs FROM runs WHERE jobs LIKE '%static%' AND jobs LIKE '%proof%' ORDER BY at DESC LIMIT 25;
```
