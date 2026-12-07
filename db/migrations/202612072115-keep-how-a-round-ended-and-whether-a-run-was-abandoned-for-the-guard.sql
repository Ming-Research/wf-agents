-- A round that ended keeps how it ended: it came back with a return, it failed, or the run guard stopped it; and a run
-- abandoned keeps whether the walk abandoned it because the guard stopped its round twice in a row. The walk reads both
-- to abandon the run of a work that never ends whose round the guard stopped twice in a row of failed rounds, and to
-- count such runs of its cell in a row. No run was abandoned for the guard before the walk did it, so the new column of
-- `abandoned` is 0 for every row kept before.
ALTER TABLE abandoned ADD COLUMN guarded INTEGER NOT NULL DEFAULT 0 CHECK (guarded IN (0, 1));

-- Each round kept before reads as it ended, from what came back of it, so the table of returns is made anew with each of
-- its rows carried across whole and how it ended beside it. The return that ends a run's round of a number is the run's
-- return of that number, in the order of their places, and what came back of a round that failed says why. A round
-- that ended after its run was abandoned kept nothing of what came back, and reads as come back.
ALTER TABLE returned RENAME TO returned_before;
CREATE TABLE returned (
    work INTEGER NOT NULL,
    at INTEGER NOT NULL,
    run INTEGER NOT NULL,
    calls_allowed INTEGER CHECK (calls_allowed IS NULL OR calls_allowed >= 1),
    calls_samples INTEGER CHECK ((calls_samples IS NULL) = (calls_allowed IS NULL)),
    calls_whole_flow INTEGER CHECK ((calls_whole_flow IS NULL) = (calls_allowed IS NULL)
        AND (calls_whole_flow IS NULL OR calls_whole_flow IN (0, 1))),
    ended TEXT NOT NULL DEFAULT 'came_back' CHECK (ended IN ('came_back', 'failed', 'guarded')),
    PRIMARY KEY (work, at),
    FOREIGN KEY (work, run) REFERENCES started (work, run)
);
INSERT INTO returned (work, at, run, calls_allowed, calls_samples, calls_whole_flow, ended)
WITH numbered AS (
    SELECT work, at, run, row_number() OVER (PARTITION BY work, run ORDER BY at) AS round FROM returned_before
),
endings AS (
    SELECT n.work, n.at,
        CASE json_extract(b.back, '$.Failed.failure') WHEN 'guarded' THEN 'guarded' ELSE 'failed' END AS ended
    FROM numbered n
    JOIN back b ON b.work = n.work AND b.run = n.run AND b.round = n.round
    WHERE json_type(b.back, '$.Failed') IS NOT NULL
)
SELECT r.work, r.at, r.run, r.calls_allowed, r.calls_samples, r.calls_whole_flow, coalesce(e.ended, 'came_back')
FROM returned_before r
LEFT JOIN endings e ON e.work = r.work AND e.at = r.at;
DROP TABLE returned_before;
