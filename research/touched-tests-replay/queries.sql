-- The queries of research/touched-tests-replay.md, over the engine's records (the tool `query`), as they were run on
-- 2026-11-30. Each result named here is kept beside this file, or quoted in the report where it is a few rows.

-- Q1. Each test that failed in a check before a merge of a wf-agents work, with whether a fast run of the same work ran
-- it before that check. Kept as `failed-in-full-checks.json`.
SELECT t.work, t.at, t.commit_id, tn.unit, tn.name,
       EXISTS(SELECT 1 FROM timed f JOIN timed_tests ft ON ft.work = f.work AND ft.at = f.at
              WHERE f.work = t.work AND f.source = 'fast' AND f.at < t.at AND ft.test = tt.test) AS ran_fast_before
FROM timed t JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
     JOIN timed_tests tt ON tt.work = t.work AND tt.at = t.at JOIN test_names tn ON tn.test = tt.test
WHERE t.source = 'full' AND i.project = 'wf-agents' AND tt.passed = 0
ORDER BY t.work, t.at;

-- Q2. How many checks before a merge wf-agents' works ran, in how many works. Result: 122 checks, 80 works, the first
-- of them work 28.
SELECT count(DISTINCT t.work || '/' || t.asking) AS checks, count(DISTINCT t.work) AS works, min(t.work) AS first_work
FROM timed t JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
WHERE t.source = 'full' AND i.project = 'wf-agents';

-- Q3. Each unit's tests and their time in the merged checks of works 590 and later: each test's mean over the runs that
-- passed it, summed by unit. Kept as `unit-times.csv`.
SELECT unit, count(*) AS tests, CAST(sum(ms) AS INTEGER) AS total_ms, CAST(max(ms) AS INTEGER) AS max_ms
FROM (SELECT tn.unit AS unit, tn.test AS test, avg(tt.millis) AS ms
      FROM timed t JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
           JOIN timed_tests tt ON tt.work = t.work AND tt.at = t.at JOIN test_names tn ON tn.test = tt.test
      WHERE t.source = 'full' AND i.project = 'wf-agents' AND t.work >= 590 AND tt.passed = 1
      GROUP BY tn.test)
GROUP BY unit ORDER BY total_ms DESC;

-- Q4. How many versions of `head` each merged wf-agents work of 560 and later had. Result: 27 works, a mean of 4.63, the
-- most 12; by count, 1: 5 works, 2: 5, 3: 2, 4: 1, 5: 6, 6: 2, 8: 2, 9: 1, 10: 1, 11: 1, 12: 1 (median 5).
SELECT count(*) AS works, avg(n) AS mean_heads, max(n) AS most
FROM (SELECT h.work AS work, count(*) AS n
      FROM (SELECT work FROM writes WHERE block = 'head' UNION ALL SELECT work FROM written WHERE block = 'head') h
           JOIN works w ON w.number = h.work JOIN items i ON i.number = w.item
      WHERE i.project = 'wf-agents' AND h.work >= 560
        AND EXISTS (SELECT 1 FROM writes m WHERE m.work = h.work AND m.block = 'merged')
      GROUP BY h.work);

-- Q5. The wall time of the fast workflow's test job in wf-agents' works of 580 and later. Result: 248 jobs, median
-- 50 s, 90th percentile 108 s.
WITH j AS (SELECT j.millis AS millis FROM timed_jobs j JOIN timed t ON t.work = j.work AND t.at = j.at
                JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
           WHERE t.source = 'fast' AND j.name = 'test' AND i.project = 'wf-agents' AND t.work >= 580)
SELECT (SELECT count(*) FROM j) AS n,
       (SELECT millis FROM j ORDER BY millis LIMIT 1 OFFSET (SELECT count(*) / 2 FROM j)) AS median_ms,
       (SELECT millis FROM j ORDER BY millis LIMIT 1 OFFSET (SELECT count(*) * 9 / 10 FROM j)) AS p90_ms;

-- Q6. The wall time of each job of the full workflow in wf-agents' works of 580 and later. Result (19 runs each, mean
-- and most, in seconds): test 1 of 3 108.6 and 224; test 2 of 3 93.7 and 263; test 3 of 3 112.8 and 175; page tests
-- 146.8 and 171; page 73.5 and 91; lint 41.9 and 75; check 10.9; tree 9.9; scope 6.5.
SELECT j.name, count(*) AS n, CAST(avg(j.millis) AS INTEGER) AS avg_ms, max(j.millis) AS max_ms
FROM timed_jobs j JOIN timed t ON t.work = j.work AND t.at = j.at JOIN works w ON w.number = t.work
     JOIN items i ON i.number = w.item
WHERE t.source = 'full' AND i.project = 'wf-agents' AND t.work >= 580
GROUP BY j.name;

-- Q7. What a round of each cell cost in wf-agents' works of 560 and later, in micro-dollars. Result: I1 484,925 in 517
-- rounds; T1 174,078 in 128; T2 216,880 in 123; T3 96,630 in 88; T4 217,674 in 83.
SELECT st.cell, count(*) AS rounds, CAST(avg(s.usd_micros) AS INTEGER) AS avg_usd_micros
FROM spent s JOIN started st ON st.work = s.work AND st.run = s.run JOIN works w ON w.number = s.work
     JOIN items i ON i.number = w.item
WHERE i.project = 'wf-agents' AND s.work >= 560
GROUP BY st.cell ORDER BY st.cell;

-- Q8. The runs of work 553 from its check before the merge on. Result: M1 run 190 at 1213; I1 runs 191 (at 1222, for
-- `check`), 195 and 197 (for the results of its calls); T1 198, T2 199, T3 200; M1 201; M2 202.
SELECT at, run, cell, because FROM started WHERE work = 553 AND at >= 1200 ORDER BY at LIMIT 30;
