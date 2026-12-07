-- The most calls of each tool that one return asked for, on the real store: a call (halted) belongs to the return of
-- its run read last before it (the latest `returned` of the same work and run at or before the call's place).
WITH calls AS (
  SELECT h.work, h.at, h.run, json_extract(hs.what, '$.Asked.Tool.name') AS tool,
         (SELECT max(r.at) FROM returned r WHERE r.work = h.work AND r.run = h.run AND r.at <= h.at) AS ret
  FROM halted h JOIN halts hs ON hs.work = h.work AND hs.halt = h.halt
  WHERE json_extract(hs.what, '$.Asked.Tool.name') IS NOT NULL
),
per AS (SELECT tool, work, ret, count(*) AS n FROM calls WHERE ret IS NOT NULL GROUP BY tool, work, ret)
SELECT tool, count(*) AS returns, max(n) AS most,
       sum(CASE WHEN n > 1 THEN 1 ELSE 0 END) AS over_one,
       sum(CASE WHEN n > 2 THEN 1 ELSE 0 END) AS over_two,
       sum(CASE WHEN n > 4 THEN 1 ELSE 0 END) AS over_four,
       sum(CASE WHEN n > 8 THEN 1 ELSE 0 END) AS over_eight
FROM per GROUP BY tool ORDER BY returns DESC;
