-- Replay, on the engine's store, of the limit of leaves (item 1243), written to the walk's own definition
-- (`Walk::left_to_the_limit` in crates/decide/src/walk.rs): for each recorded start of a cell whose causes are all
-- changed blocks (no results, no first run), how many of the cell's finished runs before it, newest first, each left
-- every one of those blocks undealt with at the version this start was told of, up to four. `row` is 4 where four or
-- more. Run through the `query` tool.
--
-- What each term follows in the walk:
--  * a run that asked for calls is passed over: its calls are those made after its last returned round ended and
--    before it finished (`asked_by`);
--  * a run that was told to hand in what it had (`hurried`) ends the row, as does a run that did not leave every one of
--    the blocks; a run left a block where the block was among its causes and the latest version it was told of, the one
--    it started from or one put in to its round (`tl`), is the version this start is told of (`basis`). The versions
--    are compared by their places: the walk compares them by meaning, a version that changes nothing in meaning being
--    no new data, so the query counts a row no longer than the walk's;
--  * the owner's last letting the cell go on before the start (`let_go`) cuts the row: runs that started at or before it
--    do not count.
--
-- The whole store at once did not finish, so the query reads a slice of works at a time: the six `BETWEEN 400 AND 499` are
-- the slice, changed together. The first run of each cell has no run before it and is not counted. A cause of
-- `started.because` is read as text where it is `{"Changed":{"block":"<name>",...}}` (the check at the end of the
-- document `leaves-limit-measured.md` counts the causes in another form).
WITH
ret AS (SELECT work, run, max(at) AS ended FROM returned WHERE work BETWEEN 400 AND 499 GROUP BY work, run),
hl AS MATERIALIZED (SELECT work, run, at FROM halted WHERE work BETWEEN 400 AND 499),
runs AS (
  SELECT s.work, s.cell, s.run, s.at AS sa, s.because,
         CASE WHEN f.at IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM hl
                WHERE hl.work = s.work AND hl.run = s.run AND hl.at < f.at AND hl.at > coalesce(ret.ended, -1))
              THEN 1 ELSE 0 END AS plain
  FROM started s
  LEFT JOIN finished f ON f.work = s.work AND f.run = s.run
  LEFT JOIN ret ON ret.work = s.work AND ret.run = s.run
  WHERE s.work BETWEEN 400 AND 499),
seq AS MATERIALIZED (
  SELECT runs.*,
         coalesce(sum(plain) OVER (PARTITION BY work, cell ORDER BY run
                                   ROWS BETWEEN UNBOUNDED PRECEDING AND 1 PRECEDING), 0) AS k,
         sum(plain) OVER (PARTITION BY work, cell ORDER BY run
                          ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) AS idx
  FROM runs),
hu AS MATERIALIZED (SELECT DISTINCT work, run FROM hurried WHERE work BETWEEN 400 AND 499),
tl AS MATERIALIZED (
  SELECT work, run, block, max(v) AS told
  FROM (SELECT work, run, block, version AS v FROM basis WHERE work BETWEEN 400 AND 499
        UNION ALL
        SELECT work, run, block, version FROM put_in WHERE work BETWEEN 400 AND 499)
  GROUP BY work, run, block),
cand AS (
  SELECT work, cell, run, sa, k, because AS rbecause,
         (SELECT max(l.at) FROM let_go l WHERE l.work = seq.work AND l.cell = seq.cell AND l.at < seq.sa) AS lg
  FROM seq
  WHERE k >= 2 AND json_array_length(because) > 0
    AND NOT EXISTS (SELECT 1 FROM json_each(seq.because) j WHERE j.type <> 'object' OR j.value NOT LIKE '{"Changed":%')),
pj AS (
  SELECT c.work, c.run AS r, n.n AS j, p.run AS p, p.sa AS psa, p.because AS pbecause, c.lg, c.rbecause
  FROM cand c, (SELECT 1 AS n UNION ALL SELECT 2 UNION ALL SELECT 3 UNION ALL SELECT 4) n
  JOIN seq p ON p.work = c.work AND p.cell = c.cell AND p.plain = 1 AND p.idx = c.k - n.n + 1),
ok AS (
  SELECT pj.work, pj.r, pj.j,
         CASE WHEN pj.psa > coalesce(pj.lg, -1)
               AND NOT EXISTS (SELECT 1 FROM hu WHERE hu.work = pj.work AND hu.run = pj.p)
               AND NOT EXISTS (
                 SELECT 1 FROM json_each(pj.rbecause) j2
                 WHERE NOT (instr(pj.pbecause, '{"Changed":{"block":"' || json_extract(j2.value, '$.Changed.block') || '"') > 0
                            AND coalesce((SELECT tl.told FROM tl
                                          WHERE tl.work = pj.work AND tl.run = pj.p
                                            AND tl.block = json_extract(j2.value, '$.Changed.block'))
                                         = (SELECT b4.version FROM basis b4
                                            WHERE b4.work = pj.work AND b4.run = pj.r
                                              AND b4.block = json_extract(j2.value, '$.Changed.block')), 0)))
              THEN 1 ELSE 0 END AS ok
  FROM pj),
held AS (
  SELECT work, r, coalesce(min(CASE WHEN ok = 0 THEN j - 1 END), max(j)) AS row
  FROM ok GROUP BY work, r)
SELECT wk.flow, s.cell, held.row, count(*) AS enterings, count(DISTINCT held.work) AS works,
       min(held.work) AS sample_work, min(held.r) AS sample_run, group_concat(held.work || ':' || held.r) AS at_runs
FROM held JOIN works wk ON wk.number = held.work JOIN started s ON s.work = held.work AND s.run = held.r
WHERE held.row >= 2
GROUP BY wk.flow, s.cell, held.row
ORDER BY held.row DESC, enterings DESC;
