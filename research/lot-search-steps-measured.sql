-- What a step of a lot's search costs when it runs only what failed, against a whole step, read from the engine's store
-- with the tool `query` (research/lot-search-steps-measured.md).

-- S1. Each round of the check whose full workflows' first runs had a failed job, by project and class: how many, the
-- mean wall seconds and job-minutes of the whole round's full workflows, and those of its step that runs only what
-- failed (the fast run on the commit judged, else the full workflows that had a failed job, alone).
WITH reading AS (
  SELECT t.work, t.at, t.asking, t.source, t.commit_id, t.again, i.project,
    (SELECT max(j.created_at + coalesce(j.queued_millis, 0) + j.millis) - min(j.created_at) FROM timed_jobs j
      WHERE j.work = t.work AND j.at = t.at AND j.created_at IS NOT NULL AND j.millis IS NOT NULL) AS wall,
    (SELECT coalesce(sum(j.millis), 0) FROM timed_jobs j WHERE j.work = t.work AND j.at = t.at) AS job,
    (SELECT count(*) FROM timed_jobs j WHERE j.work = t.work AND j.at = t.at AND j.passed = 0) AS red
  FROM timed t
  JOIN works k ON k.number = t.work
  JOIN items i ON i.number = k.item
  WHERE t.work IS NOT NULL AND t.asking LIKE 'run/%' AND i.project IN ('Whitefoot', 'wf-agents')
), round AS (
  SELECT project, work, asking, commit_id, max(wall) AS wall, sum(job) AS job, sum(red > 0) AS red,
    sum(wall IS NULL) AS untimed
  FROM reading WHERE source = 'full' AND again = 0
  GROUP BY project, work, asking, commit_id
), red_round AS (
  SELECT * FROM round WHERE red > 0 AND untimed = 0
), named AS (
  SELECT r.work, r.asking, r.commit_id, max(f.wall) AS wall, sum(f.job) AS job
  FROM red_round r
  JOIN reading f ON f.work = r.work AND f.asking = r.asking AND f.commit_id = r.commit_id
    AND f.source = 'fast' AND f.again = 0
  GROUP BY r.work, r.asking, r.commit_id
), workflows AS (
  SELECT r.work, r.asking, r.commit_id, max(f.wall) AS wall, sum(f.job) AS job
  FROM red_round r
  JOIN reading f ON f.work = r.work AND f.asking = r.asking AND f.commit_id = r.commit_id
    AND f.source = 'full' AND f.again = 0 AND f.red > 0
  GROUP BY r.work, r.asking, r.commit_id
)
SELECT r.project,
  CASE WHEN n.work IS NOT NULL THEN 'named' ELSE 'workflows' END AS class,
  count(*) AS rounds,
  avg(r.wall) / 1000.0 AS whole_s,
  avg(r.job) / 60000.0 AS whole_job_min,
  avg(coalesce(n.wall, w.wall)) / 1000.0 AS step_s,
  avg(coalesce(n.job, w.job)) / 60000.0 AS step_job_min
FROM red_round r
LEFT JOIN named n ON n.work = r.work AND n.asking = r.asking AND n.commit_id = r.commit_id
LEFT JOIN workflows w ON w.work = r.work AND w.asking = r.asking AND w.commit_id = r.commit_id
WHERE coalesce(n.wall, w.wall) IS NOT NULL
GROUP BY r.project, class
ORDER BY r.project, class;

-- S2, after launch (#909). The runs each step of a search asked for, by project: the readings kept with the source
-- `search`, with their wall seconds and job-minutes; and the verdicts on lots of more than one with their steps, as
-- research/merge-lots-estimated.sql Q4 reads them.
SELECT i.project, count(*) AS runs,
  avg((SELECT max(j.created_at + coalesce(j.queued_millis, 0) + j.millis) - min(j.created_at) FROM timed_jobs j
    WHERE j.work = t.work AND j.at = t.at AND j.created_at IS NOT NULL AND j.millis IS NOT NULL)) / 1000.0 AS step_s,
  avg((SELECT coalesce(sum(j.millis), 0) FROM timed_jobs j WHERE j.work = t.work AND j.at = t.at)) / 60000.0 AS step_job_min
FROM timed t
JOIN works k ON k.number = t.work
JOIN items i ON i.number = k.item
WHERE t.source = 'search'
GROUP BY i.project;
