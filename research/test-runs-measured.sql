-- The queries behind research/test-runs-measured.md, each a read-only `query` of the engine's records, as run on
-- 2026-12-02. A version of `test_runs` over 64 KiB cannot be loaded by `query` ("string or blob too big"), so the
-- queries that read a version's text leave those out by `octet_length`, which does not load it.

-- 1. The versions of the datum, and those too long to read.
SELECT count(*) AS n, count(DISTINCT work) AS works, sum(octet_length(content)) AS bytes,
       sum(octet_length(content) >= 65536) AS too_big
FROM contents WHERE block = 'test_runs';

-- 2. Each round of the test review that was given versions of the datum: how many, their bytes, the characters of
-- its whole message (`g`), the tokens of context before it (`pc`, the latest round of the same session) and at its
-- first call (`fc`), its model, its own calls (`oc`) and the calls of the same session after it (`lc`). The session is
-- counted by the `sessions` rows of the line before the round. The tokens per character are (fc - pc) / g, taken where
-- the message is over 100,000 characters.
WITH tr AS (
  SELECT f.work, f.run, f.round, f.attempt, f.at,
    (SELECT count(*) FROM sessions se WHERE se.work = f.work AND se.line = 'code_reviewer' AND se.at < f.at) AS sess,
    (SELECT count(*) FROM json_each(f.filled) j WHERE json_extract(j.value, '$.Whole.block') = 'test_runs') AS nv,
    (SELECT sum(octet_length(c.content)) FROM json_each(f.filled) j
       JOIN contents c ON c.work = f.work AND c.block = 'test_runs' AND c.version = json_extract(j.value, '$.Whole.version')
       WHERE json_extract(j.value, '$.Whole.block') = 'test_runs') AS trc
  FROM filled f JOIN started s ON s.work = f.work AND s.run = f.run
  WHERE s.cell = 'T2' AND f.filled LIKE '%"block":"test_runs"%'),
cr AS (
  SELECT f.work, f.at, m.calls, sp.context_tokens AS ctx,
    (SELECT count(*) FROM sessions se WHERE se.work = f.work AND se.line = 'code_reviewer' AND se.at < f.at) AS sess
  FROM filled f JOIN started s ON s.work = f.work AND s.run = f.run
  JOIN measured m ON m.work = f.work AND m.run = f.run AND m.round = f.round AND m.attempt = f.attempt
  LEFT JOIN spent sp ON sp.work = f.work AND sp.run = f.run AND sp.round = f.round
  WHERE s.cell IN ('T1', 'T2', 'T3') AND f.work IN (SELECT work FROM tr))
SELECT tr.work AS w, tr.run AS r, tr.sess AS s, tr.nv, tr.trc, m.given AS g, m.calls AS oc, m.first_context AS fc,
  (SELECT cr.ctx FROM cr WHERE cr.work = tr.work AND cr.sess = tr.sess AND cr.at < tr.at ORDER BY cr.at DESC LIMIT 1) AS pc,
  (SELECT substr(r.model, 8, 4) FROM ran r WHERE r.work = tr.work AND r.run = tr.run AND r.round = tr.round
     AND r.attempt = tr.attempt) AS mo,
  (SELECT coalesce(sum(cr.calls), 0) FROM cr WHERE cr.work = tr.work AND cr.sess = tr.sess AND cr.at > tr.at) AS lc,
  sp.usd_micros AS u, sp.cache_written_tokens AS wr, sp.context_tokens AS ctx
FROM tr
LEFT JOIN measured m ON m.work = tr.work AND m.run = tr.run AND m.round = tr.round AND m.attempt = tr.attempt
LEFT JOIN spent sp ON sp.work = tr.work AND sp.run = tr.run AND sp.round = tr.round
ORDER BY tr.work, tr.at;

-- 3. What the versions given to the test review hold, part by part, and what each way of giving them would leave.
-- A part runs from its title to the next title. `tail_beside_failed` is the end of a failed step's log printed beneath
-- a job in a result that also lists tests that did not pass; `red` is a result where something did not pass.
WITH g AS (
  SELECT f.work, CAST(json_extract(j.value, '$.Whole.version') AS INTEGER) AS version
  FROM filled f JOIN started s ON s.work = f.work AND s.run = f.run, json_each(f.filled) j
  WHERE s.cell = 'T2' AND f.filled LIKE '%"block":"test_runs"%' AND json_extract(j.value, '$.Whole.block') = 'test_runs'),
v AS (
  SELECT c.work, c.version, c.content AS c, length(c.content) AS len
  FROM g JOIN contents c ON c.work = g.work AND c.block = 'test_runs' AND c.version = g.version
  WHERE octet_length(c.content) < 65536),
p AS (
  SELECT work, version, c, len,
    instr(c, char(10)||'The tests that did not pass:'||char(10)) AS pf,
    instr(c, char(10)||'The jobs:'||char(10)) AS pj,
    instr(c, char(10)||'The tests that passed:'||char(10)) AS pp,
    instr(c, char(10)||'The tests the fast check''s time did not let finish:') AS ps,
    instr(c, '(The result is cut here') AS pc,
    instr(c, 'The end of what its failed step printed:') AS pt
  FROM v),
e AS (
  SELECT *,
    CASE WHEN pf > 0 THEN min(len + 1, iif(pj > pf, pj, len + 1), iif(pp > pf, pp, len + 1), iif(ps > pf, ps, len + 1),
      iif(pc > pf, pc, len + 1)) - pf ELSE 0 END AS failed_len,
    CASE WHEN pj > 0 THEN min(len + 1, iif(pf > pj, pf, len + 1), iif(pp > pj, pp, len + 1), iif(ps > pj, ps, len + 1),
      iif(pc > pj, pc, len + 1)) - pj ELSE 0 END AS jobs_len,
    CASE WHEN pp > 0 THEN min(len + 1, iif(pc > pp, pc, len + 1)) - pp ELSE 0 END AS passed_len,
    min(len + 1, iif(pf > 0, pf, len + 1), iif(pj > 0, pj, len + 1), iif(pp > 0, pp, len + 1), iif(ps > 0, ps, len + 1),
      iif(pc > 0, pc, len + 1)) - 1 AS head_len
  FROM p),
t AS (
  SELECT *,
    CASE WHEN pt > 0 THEN min(CASE WHEN pj > 0 THEN pj + jobs_len ELSE len + 1 END,
      pt + 46 + instr(substr(c, pt + 46), char(10)||'```'||char(10)) + 4) - pt ELSE 0 END AS tail_len,
    (pf > 0 OR pt > 0 OR ps > 0) AS red
  FROM e)
SELECT count(*) AS given, sum(len) AS chars, sum(head_len) AS head, sum(failed_len) AS failed, sum(jobs_len) AS jobs,
  sum(passed_len) AS passed, sum(tail_len) AS tail,
  sum(CASE WHEN pf > 0 AND pt > 0 THEN tail_len ELSE 0 END) AS tail_beside_failed,
  sum(red) AS red_versions,
  sum(CASE WHEN red THEN len ELSE head_len END) AS way_line_red_whole,
  sum(len - CASE WHEN pf > 0 AND pt > 0 THEN tail_len ELSE 0 END) AS tail_fixed,
  sum(pc > 0) AS cut
FROM t;

-- 4. How often a result of this project's fast workflow whose `test` job failed with a test that did not pass also
-- gives the end of that job's log.
SELECT work >= 620 AS recent, count(*) AS red_with_failed_tests,
  sum(instr(content, 'The end of what its failed step printed:') > 0) AS with_log_end
FROM contents
WHERE block = 'test_runs' AND octet_length(content) < 65536 AND instr(content, 'Ming-Research/wf-agents/') > 0
  AND instr(content, char(10)||'The tests that did not pass:'||char(10)) > 0 AND instr(content, '- test: failed') > 0
GROUP BY 1;

-- 5. The calls of the test review, before `timed` began (2026-11-23 15:54 UTC), between it and the merge of #499
-- (2026-11-26 10:15:43 UTC), and after; how many ended within 15 s, and how many ran CI (a row of `timed` asked by
-- the call).
SELECT CASE WHEN tc < 1795449285159 THEN '0 before timed' WHEN tc < 1795688143000 THEN '1 timed, before datum'
  ELSE '2 with datum' END AS span,
  count(*) AS calls, sum(td - tc < 15000) AS under_15s, max(td - tc) AS longest_ms, sum(ci) AS ran_ci
FROM (
  SELECT c.work, c.call,
    (SELECT m.time FROM moments m WHERE m.work = c.work AND m.place <= c.at ORDER BY m.place DESC LIMIT 1) AS tc,
    (SELECT m.time FROM moments m JOIN done d ON d.work = m.work WHERE d.work = c.work AND d.call = c.call
       AND m.place <= d.at ORDER BY m.place DESC LIMIT 1) AS td,
    (SELECT count(*) FROM timed t WHERE t.work = c.work AND t.asking = 'call/' || c.call) > 0 AS ci
  FROM called c JOIN started s ON s.work = c.work AND s.run = c.run WHERE s.cell = 'T2')
GROUP BY span;

-- 6. The runs of the test review in the same three spans.
SELECT CASE WHEN t < 1795449285159 THEN '0 before timed' WHEN t < 1795688143000 THEN '1 timed, before datum'
  ELSE '2 with datum' END AS span, count(*) AS t2_runs, count(DISTINCT work) AS works
FROM (SELECT s.work, (SELECT m.time FROM moments m WHERE m.work = s.work AND m.place <= s.at
        ORDER BY m.place DESC LIMIT 1) AS t
      FROM started s WHERE s.cell = 'T2')
GROUP BY span;

-- 7. Of the calls each round of the test review had before it, those the evidence it read names, by the run's
-- GitHub number or the first seven characters of its commit: an upper bound on what giving only the named calls keeps.
WITH t2 AS MATERIALIZED (
  SELECT DISTINCT f.work, f.run, s.at AS sat FROM filled f JOIN started s ON s.work = f.work AND s.run = f.run
  WHERE s.cell = 'T2' AND f.filled LIKE '%"block":"test_runs"%'),
ev AS MATERIALIZED (
  SELECT t2.work, t2.run, t2.sat, c.content AS e FROM t2
  JOIN basis b ON b.work = t2.work AND b.run = t2.run AND b.block = 'evidence'
  JOIN contents c ON c.work = t2.work AND c.block = 'evidence' AND c.version = b.version
  WHERE octet_length(c.content) < 65536),
tv AS MATERIALIZED (
  SELECT work, version, octet_length(content) AS b,
    CASE WHEN instr(content, 'actions/runs/') > 0 THEN substr(content, instr(content, 'actions/runs/') + 13, 11) END AS rid,
    CASE WHEN instr(content, 'on the commit ') > 0 THEN substr(content, instr(content, 'on the commit ') + 14, 7) END AS cm
  FROM contents WHERE block = 'test_runs' AND work IN (SELECT work FROM t2) AND octet_length(content) < 65536),
pairs AS (
  SELECT ev.work, ev.run, tv.b,
    ((tv.rid IS NOT NULL AND instr(ev.e, tv.rid) > 0) OR (tv.cm IS NOT NULL AND instr(ev.e, tv.cm) > 0)) AS named
  FROM ev JOIN tv ON tv.work = ev.work AND tv.version < ev.sat)
SELECT count(DISTINCT work || '-' || run) AS runs, count(*) AS calls_up_to_then, sum(b) AS bytes_up_to_then,
  sum(named) AS named_calls, sum(CASE WHEN named THEN b ELSE 0 END) AS named_bytes
FROM pairs;

-- 8. The cost of each model's rounds in 16 groups (by the share of tokens written to the cache, and by the share of
-- output), for fitting a price to each kind of token by least squares.
WITH x AS (
  SELECT r.model, sp.usd_micros AS u, sp.uncached_tokens - sp.cache_written_tokens AS fr, sp.cache_written_tokens AS w,
    sp.cached_tokens AS rd, sp.output_tokens AS o
  FROM spent sp JOIN ran r ON r.work = sp.work AND r.run = sp.run AND r.round = sp.round AND r.attempt = 1
  WHERE sp.cache_written_tokens IS NOT NULL AND sp.unpriced = 0 AND r.model IN ('claude-sonnet-5-5', 'claude-opus-5-5')),
y AS (
  SELECT *, ntile(4) OVER (PARTITION BY model ORDER BY w * 1.0 / (rd + w + 1)) AS a,
    ntile(4) OVER (PARTITION BY model ORDER BY o * 1.0 / (rd + w + 1)) AS b
  FROM x)
SELECT model, a, b, count(*) AS n, sum(u) AS u, sum(fr) AS fr, sum(w) AS w, sum(rd) AS rd, sum(o) AS o
FROM y GROUP BY model, a, b;

-- 9. What the rule built removes: the end of a log beneath this project's `test` job, in a result that lists a test as
-- failed or stopped and none as not built. `passed` is the characters of the tests that passed, which are given whole
-- and so not part of what is removed.
WITH g AS (
  SELECT f.work, CAST(json_extract(j.value, '$.Whole.version') AS INTEGER) AS version
  FROM filled f JOIN started s ON s.work = f.work AND s.run = f.run, json_each(f.filled) j
  WHERE s.cell = 'T2' AND f.filled LIKE '%"block":"test_runs"%' AND json_extract(j.value, '$.Whole.block') = 'test_runs'),
v AS (
  SELECT c.work, c.version, c.content AS c, length(c.content) AS len
  FROM g JOIN contents c ON c.work = g.work AND c.block = 'test_runs' AND c.version = g.version
  WHERE octet_length(c.content) < 65536),
p AS (
  SELECT work, version, c, len,
    instr(c, char(10)||'The tests that did not pass:'||char(10)) AS pf,
    instr(c, char(10)||'The jobs:'||char(10)) AS pj,
    instr(c, char(10)||'The tests that passed:'||char(10)) AS pp,
    instr(c, char(10)||'The tests the fast check''s time did not let finish:') AS ps,
    instr(c, '(The result is cut here') AS pc,
    instr(c, char(10)||'- test: failed') AS tj,
    instr(c, 'Ming-Research/wf-agents/actions') > 0 AS wf,
    instr(c, ': not built: ') > 0 AS nb
  FROM v),
e AS (
  SELECT *,
    CASE WHEN pf > 0 THEN min(len + 1, iif(pj > pf, pj, len + 1), iif(pp > pf, pp, len + 1), iif(ps > pf, ps, len + 1),
      iif(pc > pf, pc, len + 1)) - pf ELSE 0 END AS failed_len,
    CASE WHEN pp > 0 THEN min(len + 1, iif(pc > pp, pc, len + 1)) - pp ELSE 0 END AS passed_len,
    CASE WHEN tj > 0 THEN tj + instr(substr(c, tj + 1), char(10)) ELSE 0 END AS e1
  FROM p),
f AS (
  SELECT *, (e1 > 0 AND substr(c, e1 + 1, 42) = '  The end of what its failed step printed:') AS has_tail, e1 + 44 AS fs
  FROM e),
h AS (SELECT *, CASE WHEN has_tail THEN substr(c, fs, instr(substr(c, fs), char(10)) - 1) ELSE '' END AS fence FROM f),
k AS (SELECT *, CASE WHEN has_tail THEN instr(substr(c, fs + length(fence)), char(10)||fence) ELSE 0 END AS rel FROM h),
t AS (
  SELECT *,
    CASE WHEN has_tail THEN (CASE WHEN rel > 0 THEN fs + 2 * length(fence) + rel ELSE iif(pc > 0, pc, len + 1) END) - e1
      ELSE 0 END AS tail_len,
    (has_tail AND wf AND NOT nb AND ((pf > 0 AND instr(substr(c, pf, failed_len), ': failed') > 0) OR ps > 0)) AS removable
  FROM k)
SELECT count(*) AS given, sum(len) AS chars, sum(passed_len) AS passed, sum(has_tail AND wf) AS test_tails,
  sum(CASE WHEN has_tail AND wf THEN tail_len ELSE 0 END) AS test_tail_chars,
  sum(has_tail AND wf AND nb) AS test_tails_with_unbuilt, sum(removable) AS removable_n,
  sum(CASE WHEN removable THEN tail_len ELSE 0 END) AS removable_chars, sum(has_tail AND rel = 0) AS tails_unclosed,
  sum(pc > 0) AS cut
FROM t;
