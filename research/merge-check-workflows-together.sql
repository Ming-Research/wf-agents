-- The queries of research/merge-check-workflows-together.md, over the engine's records (the tool `query`).
-- The window is 2026-11-25 00:00 to 2026-11-27 00:00 UTC, in milliseconds since 1970. `timed.at` and the `at` of
-- `rounds` and `returned` are places in a work's records; `moments` gives the time of each place.

-- 1. How long each check round of a Whitefoot work took, from its round's beginning to its return, in minutes, sorted.
WITH r AS (SELECT work, run, at, row_number() OVER (PARTITION BY work, run ORDER BY at) AS n FROM rounds),
     e AS (SELECT work, run, at, row_number() OVER (PARTITION BY work, run ORDER BY at) AS n FROM returned),
     c AS (SELECT DISTINCT t.work AS work,
                  CAST(substr(t.asking, 5, instr(substr(t.asking, 5), '/') - 1) AS INTEGER) AS run,
                  CAST(substr(t.asking, instr(t.asking, '/round/') + 7) AS INTEGER) AS n
           FROM timed t JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
           WHERE t.source = 'full' AND t.asking LIKE 'run/%' AND i.project = 'Whitefoot'),
     d AS (SELECT c.work AS work, c.run AS run, c.n AS n,
                  (SELECT time FROM moments m WHERE m.work = c.work AND m.place <= r.at ORDER BY place DESC LIMIT 1) AS tb,
                  (SELECT time FROM moments m WHERE m.work = c.work AND m.place <= e.at ORDER BY place DESC LIMIT 1) AS te
           FROM c JOIN r ON r.work = c.work AND r.run = c.run AND r.n = c.n
                  JOIN e ON e.work = c.work AND e.run = c.run AND e.n = c.n)
SELECT count(*) AS checks, min(tb) AS first, max(tb) AS last, group_concat(minutes, ' ') AS sorted_minutes
FROM (SELECT round((te - tb) / 60000.0, 1) AS minutes, tb FROM d
      WHERE tb >= 1795564800000 AND tb < 1795737600000 ORDER BY minutes);

-- 2. Of the checks that ran six workflows: the sum, and the largest, of the workflows' longest jobs, in minutes, sorted.
WITH w AS (SELECT t.work AS work, t.asking AS asking, t.workflow AS workflow, max(j.millis) AS longest_job,
                  (SELECT time FROM moments m WHERE m.work = t.work AND m.place <= t.at ORDER BY place DESC LIMIT 1) AS tm
           FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at
                        JOIN works x ON x.number = t.work JOIN items i ON i.number = x.item
           WHERE t.source = 'full' AND t.asking LIKE 'run/%' AND i.project = 'Whitefoot'
           GROUP BY t.work, t.asking, t.at, t.workflow),
     p AS (SELECT work, asking, count(*) AS workflows, round(sum(longest_job) / 60000.0, 1) AS sum_min,
                  round(max(longest_job) / 60000.0, 1) AS max_min
           FROM w WHERE tm >= 1795564800000 AND tm < 1795737600000
           GROUP BY work, asking HAVING count(*) = 6)
SELECT count(*) AS checks_of_six,
       (SELECT group_concat(sum_min, ' ') FROM (SELECT sum_min FROM p ORDER BY sum_min)) AS sums_sorted,
       (SELECT group_concat(max_min, ' ') FROM (SELECT max_min FROM p ORDER BY max_min)) AS maxes_sorted
FROM p;
