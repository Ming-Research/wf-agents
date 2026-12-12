-- The numbers of #789's conclusion that the estimate of lots rests on, read again from the engine's store with the tool
-- `query` (research/merge-lots-estimated.md). Times are milliseconds since 1970: 12-06 00:00 PST is 1796544000000,
-- 12-07 00:00 PST 1796630400000, 12-07 18:30 PST 1796697000000 and 12-08 00:00 PST 1796716800000. The time of an entry
-- of a work is that of the latest moment at or before its place.

-- Q1. The checks' verdicts on Whitefoot's works in the two days: each `checked` a round of the check wrote, by value.
WITH t AS (
  SELECT w.work, w.value,
    (SELECT m.time FROM moments m WHERE m.work = w.work AND m.place <= f.at ORDER BY m.place DESC LIMIT 1) AS time
  FROM writes w
  JOIN finished f ON f.work = w.work AND f.run = w.run
  JOIN works k ON k.number = w.work
  JOIN items i ON i.number = k.item
  WHERE w.block = 'checked' AND i.project = 'Whitefoot'
)
SELECT value, count(*) AS n FROM t WHERE time >= 1796544000000 AND time < 1796697000000 GROUP BY value;

-- Q2. The merges kept of Whitefoot's works in the two days, and those of 12-06.
WITH t AS (
  SELECT x.work, x.at,
    (SELECT m.time FROM moments m WHERE m.work = x.work AND m.place <= x.at ORDER BY m.place DESC LIMIT 1) AS time
  FROM merges x
  JOIN works k ON k.number = x.work
  JOIN items i ON i.number = k.item
  WHERE i.project = 'Whitefoot'
)
SELECT count(*) AS merges, sum(time < 1796630400000) AS on_12_06 FROM t
WHERE time >= 1796544000000 AND time < 1796697000000;

-- Q3. The rounds of the check that passed in one round on 12-07: how many, and their mean in seconds, from the round's
-- beginning to its return.
WITH runs AS (
  SELECT s.work, s.run,
    (SELECT count(*) FROM rounds r WHERE r.work = s.work AND r.run = s.run) AS n,
    (SELECT min(r.at) FROM rounds r WHERE r.work = s.work AND r.run = s.run) AS began,
    (SELECT max(e.at) FROM returned e WHERE e.work = s.work AND e.run = s.run) AS ended
  FROM started s
  JOIN works k ON k.number = s.work
  JOIN items i ON i.number = k.item
  JOIN writes w ON w.work = s.work AND w.run = s.run AND w.block = 'checked' AND w.value = 'yes'
  WHERE i.project = 'Whitefoot' AND s.cell = 'M1'
), timed_runs AS (
  SELECT work, run, n,
    (SELECT m.time FROM moments m WHERE m.work = runs.work AND m.place <= runs.began ORDER BY m.place DESC LIMIT 1) AS t0,
    (SELECT m.time FROM moments m WHERE m.work = runs.work AND m.place <= runs.ended ORDER BY m.place DESC LIMIT 1) AS t1
  FROM runs
)
SELECT count(*) AS rounds, avg(t1 - t0) / 1000.0 AS mean_s FROM timed_runs
WHERE n = 1 AND t0 >= 1796630400000 AND t0 < 1796716800000;

-- Q4, after launch. Each verdict on a lot of more than one of a project, by how it came out, with its steps: the share
-- of red lots and the steps of each search. One row per work per verdict: a lot is counted once, by its last work.
SELECT c.outcome, count(*) AS lots, avg(c.steps) AS steps
FROM lot_checks c
JOIN works k ON k.number = c.work
JOIN items i ON i.number = k.item
WHERE i.project = 'Whitefoot' AND instr(c.works, ' ') > 0 AND ' ' || c.works LIKE '% ' || c.work
GROUP BY c.outcome;
