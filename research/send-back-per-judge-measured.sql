-- Replays the recorded works under two counts of the send-backs that stop a work for the owner, to answer the question in
-- `send-back-per-judge-measured.md`. Run the whole statement through the `query` tool of the engine's records.
--
-- A send is a finished run of a cell that wrote a version, mattering and not empty, of a block a cell before it watches,
-- so that the receiving cell would run again for it. `pairs` lists each receiver (`x`), sender (`s`) and block, taken from
-- the `watches` and `outputs` of the engineer flow's cell files, the sender being after the receiver in the flow's order.
-- A sender's run counts only where the receiver had finished a run before it, and one that dealt with nothing is passed
-- over. A receiver's run that had a reason from before it (`forward`: a first run, or a version written by a person, the
-- outside or a cell before it) ends every row of both counts. The owner's letting a cell go on is not read: each count
-- shows whether the work would have stopped at least once, whatever the owner did at the stop.
--
-- Old count, `old_row`: at each send, how many of the receiver's finished runs since its last run with a reason from
-- before it were ways round that dealt with something; the work stops where it is at least the old `limits.runs`, 5.
-- New count, `streak`: at each send, how many of the sender's finished runs in a row, newest first, since the
-- receiver's last such run, wrote a send; the work stops where it is at least the new `limits.runs`, 3.
--
-- The result has six parts: `receiver` (works that stop, for each receiver), `sender` (works that stop under the new
-- count, for each pair, and the longest row), `total` (works that stop under each count, and works with any send),
-- `both` (works by whether each count stops them: `a` is 1 where the old does, `b` 1 where the new does), and `named`
-- (for each work the item names: `a` the work, `b` the pair with its longest row, `works` that longest row of the new
-- count, and `longest` the longest row of the old).
WITH
plan_sends(x, s) AS (VALUES
    ('P1', 'Q1'), ('P1', 'Q2'), ('P2', 'Q1'), ('P2', 'Q2'), ('R2', 'Q1'), ('R2', 'Q2'), ('D2', 'Q1'), ('D2', 'Q2'),
    ('Q1', 'Q2')
),
plan_group(block) AS (VALUES ('plan_owner'), ('plan_agent'), ('acceptance')),
pairs(x, s, block) AS (
    SELECT * FROM (VALUES
        ('I1', 'T1', 'review'),
        ('I1', 'T2', 'test_review'),
        ('I1', 'T3', 'design_review'),
        ('I1', 'T4', 'testing'),
        ('I1', 'M1', 'check'),
        ('I1', 'I2', 'mergeable_found'),
        ('R1', 'P1', 'plan_review'),
        ('R1', 'P2', 'tree_review'),
        ('R1', 'R2', 'better_found'),
        ('R1', 'I1', 'plan_doubts'),
        ('D1', 'P1', 'plan_review'),
        ('D1', 'P2', 'tree_review'),
        ('D1', 'D2', 'better_found'),
        ('D1', 'I1', 'plan_doubts'),
        ('T1', 'T4', 'tests'),
        ('T2', 'T4', 'tests'),
        ('T3', 'T4', 'tests'))
    UNION ALL
    SELECT p.x, p.s, g.block FROM plan_sends p CROSS JOIN plan_group g
),
runs AS (
    SELECT s.work, s.run, s.cell, s.at AS began, f.at AS ended,
           coalesce(f.dealt_with = '[]', 0) AS idle,
           EXISTS (SELECT 1 FROM json_each(s.because) j
                   WHERE (j.type = 'text' AND j.value = 'NoRecord')
                      OR (j.type = 'object' AND json_extract(j.value, '$.Changed.behind') = 0)) AS forward,
           EXISTS (SELECT 1 FROM json_each(s.because) j
                   WHERE j.type = 'object' AND json_extract(j.value, '$.Changed') IS NOT NULL) AS changed
    FROM started s JOIN finished f ON f.work = s.work AND f.run = s.run
),
sender_runs AS (
    SELECT p.x, r.work, r.run, r.cell AS s, r.ended,
           EXISTS (SELECT 1 FROM writes w
                   WHERE w.work = r.work AND w.run = r.run AND w.matters = 1 AND w.empty = 0
                     AND w.block IN (SELECT q.block FROM pairs q WHERE q.x = p.x AND q.s = r.cell)) AS sent,
           coalesce((SELECT max(xr.began) FROM runs xr
                     WHERE xr.work = r.work AND xr.cell = p.x AND xr.forward AND xr.began < r.ended), 0) AS cut
    FROM runs r JOIN (SELECT DISTINCT x, s FROM pairs) p ON p.s = r.cell
    WHERE NOT r.idle
      AND EXISTS (SELECT 1 FROM runs xr WHERE xr.work = r.work AND xr.cell = p.x AND xr.ended < r.ended)
),
marked AS (
    SELECT *, sum(1 - sent) OVER (PARTITION BY work, x, s, cut ORDER BY ended) AS passes
    FROM sender_runs
),
streaks AS (
    SELECT x, work, s, ended, sent,
           CASE WHEN sent THEN sum(sent) OVER (PARTITION BY work, x, s, cut, passes ORDER BY ended) ELSE 0 END AS streak
    FROM marked
),
old_rows AS (
    SELECT e.x, e.work, e.s, e.ended,
           (SELECT count(*) FROM runs xr
            WHERE xr.work = e.work AND xr.cell = e.x AND xr.ended < e.ended
              AND xr.changed AND NOT xr.forward AND NOT xr.idle
              AND xr.ended > coalesce((SELECT max(fr.ended) FROM runs fr
                                       WHERE fr.work = e.work AND fr.cell = e.x AND fr.forward
                                         AND fr.ended < e.ended), 0)) AS old_row
    FROM sender_runs e WHERE e.sent
)
SELECT 'receiver' AS part, x AS a, 'old' AS b, count(DISTINCT work) AS works, NULL AS longest
FROM old_rows WHERE old_row >= 5 GROUP BY x
UNION ALL
SELECT 'receiver', x, 'new', count(DISTINCT work), NULL FROM streaks WHERE streak >= 3 GROUP BY x
UNION ALL
SELECT 'sender', x || ' <- ' || s, 'new', count(DISTINCT work), max(streak) FROM streaks WHERE streak >= 3 GROUP BY x, s
UNION ALL
SELECT 'total', 'all', 'old', count(DISTINCT work), NULL FROM old_rows WHERE old_row >= 5
UNION ALL
SELECT 'total', 'all', 'new', count(DISTINCT work), NULL FROM streaks WHERE streak >= 3
UNION ALL
SELECT 'total', 'all', 'with a send', count(DISTINCT work), NULL FROM sender_runs WHERE sent
UNION ALL
SELECT 'both', (o.work IS NOT NULL), (n.work IS NOT NULL), count(*), NULL
FROM (SELECT DISTINCT work FROM sender_runs WHERE sent) a
LEFT JOIN (SELECT DISTINCT work FROM old_rows WHERE old_row >= 5) o ON o.work = a.work
LEFT JOIN (SELECT DISTINCT work FROM streaks WHERE streak >= 3) n ON n.work = a.work
GROUP BY 2, 3
UNION ALL
SELECT 'named', w.work,
       (SELECT s.x || ' <- ' || s.s FROM streaks s WHERE s.work = w.work ORDER BY streak DESC LIMIT 1),
       (SELECT max(streak) FROM streaks s WHERE s.work = w.work),
       (SELECT max(old_row) FROM old_rows o WHERE o.work = w.work)
FROM (SELECT 401 AS work UNION ALL SELECT 143 UNION ALL SELECT 214 UNION ALL SELECT 293 UNION ALL SELECT 70) w
ORDER BY 1, 2, 3;

-- The check, a second statement run on its own: how many works have a judge that wrote the verdict `no` three or more
-- times in a row, reading only the verdict blocks (`review_ok`, `test_ok`, `design_ok`, `testing_ok`, `plan_ok`,
-- `tree_ok`, `checked`), with none of the replay's rules for what ends a row. It should find the same judges as the
-- `sender` part above, with the rows of each at least as long.
WITH v AS (
    SELECT w.work, r.cell AS s, f.at AS ended, w.value
    FROM writes w
    JOIN started r ON r.work = w.work AND r.run = w.run
    JOIN finished f ON f.work = w.work AND f.run = w.run
    WHERE w.block IN ('review_ok', 'test_ok', 'design_ok', 'testing_ok', 'plan_ok', 'tree_ok', 'checked')
),
m AS (
    SELECT *, sum(value <> 'no') OVER (PARTITION BY work, s ORDER BY ended) AS passes FROM v
),
k AS (
    SELECT *, CASE WHEN value = 'no' THEN sum(value = 'no') OVER (PARTITION BY work, s, passes ORDER BY ended) ELSE 0 END AS streak
    FROM m
)
SELECT s, count(DISTINCT work) AS works, max(streak) AS longest FROM k WHERE streak >= 3 GROUP BY s ORDER BY s
