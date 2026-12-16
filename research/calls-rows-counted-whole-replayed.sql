-- The rows of runs of one cell that each dealt with nothing and asked for a call, counted whole: every such run counts,
-- whether or not it asked a request new to its row (item 1309). Run through the `query` tool, read only, on the
-- engine's store; the report is `calls-rows-counted-whole-replayed.md`, and `calls-rows-counted-whole-replayed.py`
-- draws the lines from what this gives.
--
-- A run asked for a call where a halt of it has no person to give its result (`halted.who` null); a run dealt with
-- something where `finished.dealt_with` is not the empty list. A row is the cell's runs in the order they finished,
-- ended by a run that dealt with something or asked for no call; `handed` is 1 where the run that ended it dealt with
-- something, 0 where it asked for nothing and dealt with nothing, and `-` where no run has ended the row yet.
--
-- A query gives at most 200 rows, so it gives one row for each work: its flow, and `rows`, each row of the work as
-- `<cell> <runs> <handed> <began> <cents>...` with `;` between rows. `began` is the time, in seconds since 1970, of the
-- latest moment of the work at or before the row's first finish; each of `cents` is one run's spend, its rounds
-- together, in cents rounded to the nearest, in the order the runs finished.
--
-- The owner's lettings go are not read: a row the limit stopped and the owner let go on is counted whole here, as the
-- way counted whole would have seen it with no stop. Which runs asked a request new to their row is kept in a table
-- hidden from agents, so today's count cannot be replayed by a query.
--
-- The whole store at once may not finish, and a slice must hold at most 200 works, so the query reads a slice of works
-- at a time: the three `BETWEEN 1 AND 199` are the slice, changed together. It was run on 2026-12-15 for the slices 1 to
-- 199, 200 to 399, 400 to 599, 600 to 799, 800 to 953, 954, 955 to 1149 and 1150 to 1400.
WITH
asked AS MATERIALIZED (
  SELECT work, run FROM halted WHERE who IS NULL AND work BETWEEN 1 AND 199 GROUP BY work, run),
cost AS MATERIALIZED (
  SELECT work, run, sum(usd_micros) AS usd FROM spent WHERE work BETWEEN 1 AND 199 GROUP BY work, run),
runs AS MATERIALIZED (
  SELECT f.work, w.flow, s.cell, f.run, f.at,
         CASE WHEN f.dealt_with = '[]' AND a.run IS NOT NULL THEN 1 ELSE 0 END AS ao,
         CASE WHEN f.dealt_with IS NULL OR f.dealt_with <> '[]' THEN 1 ELSE 0 END AS handed,
         coalesce(c.usd, 0) AS usd
  FROM finished f
  JOIN started s ON s.work = f.work AND s.run = f.run
  JOIN works w ON w.number = f.work
  LEFT JOIN asked a ON a.work = f.work AND a.run = f.run
  LEFT JOIN cost c ON c.work = f.work AND c.run = f.run
  WHERE f.work BETWEEN 1 AND 199),
grouped AS MATERIALIZED (
  SELECT *, sum(1 - ao) OVER (PARTITION BY work, cell ORDER BY at ROWS UNBOUNDED PRECEDING) AS g FROM runs),
ends AS (SELECT work, cell, g - 1 AS g, handed FROM grouped WHERE ao = 0),
rows_ AS (
  SELECT work, flow, cell, g, count(*) AS runs, group_concat((usd + 5000) / 10000, ' ') AS cents, min(at) AS first_at
  FROM (SELECT * FROM grouped WHERE ao = 1 ORDER BY work, cell, at)
  GROUP BY work, cell, g),
told AS (
  SELECT r.work, r.flow, r.first_at,
         r.cell || ' ' || r.runs || ' ' || coalesce(e.handed, '-') || ' ' ||
         ((SELECT m.time FROM moments m WHERE m.work = r.work AND m.place <= r.first_at ORDER BY m.place DESC LIMIT 1)
           / 1000) || ' ' || r.cents AS row_
  FROM rows_ r LEFT JOIN ends e ON e.work = r.work AND e.cell = r.cell AND e.g = r.g
  ORDER BY r.work, r.first_at)
SELECT work, flow, group_concat(row_, ';') AS rows FROM told GROUP BY work ORDER BY work
