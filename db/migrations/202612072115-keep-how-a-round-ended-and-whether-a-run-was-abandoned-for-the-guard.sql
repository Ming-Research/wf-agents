-- A round that ended keeps how it ended: it came back with a return, it failed, or the run guard stopped it; and a run
-- abandoned keeps whether the walk abandoned it because the guard stopped its round twice in a row. The walk reads both
-- to abandon the run of a work that never ends whose round the guard stopped twice in a row of failed rounds, and to
-- count such runs of its cell in a row.
ALTER TABLE returned ADD COLUMN ended TEXT NOT NULL DEFAULT 'came_back'
    CHECK (ended IN ('came_back', 'failed', 'guarded'));
ALTER TABLE abandoned ADD COLUMN guarded INTEGER NOT NULL DEFAULT 0 CHECK (guarded IN (0, 1));

-- Each round kept so far reads as it ended, from what came back of it: the return that ends a run's round of a number
-- is the run's return of that number, in the order of their places, and what came back of a round that failed says
-- why. A round that ended after its run was abandoned kept nothing of what came back, and reads as come back. No run
-- was abandoned for the guard before the walk did it.
WITH numbered AS (
    SELECT work, at, run, row_number() OVER (PARTITION BY work, run ORDER BY at) AS round FROM returned
),
endings AS (
    SELECT n.work, n.at,
        CASE json_extract(b.back, '$.Failed.failure') WHEN 'guarded' THEN 'guarded' ELSE 'failed' END AS ended
    FROM numbered n
    JOIN back b ON b.work = n.work AND b.run = n.run AND b.round = n.round
    WHERE json_type(b.back, '$.Failed') IS NOT NULL
)
UPDATE returned SET ended = endings.ended FROM endings WHERE endings.work = returned.work AND endings.at = returned.at;
