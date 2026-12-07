-- Entries of each work's lists and the bytes of what it holds as text, read only, for the largest works by entries.
WITH per AS (
  SELECT w.number AS work,
    (SELECT count(*) FROM started s WHERE s.work = w.number) +
    (SELECT count(*) FROM rounds s WHERE s.work = w.number) +
    (SELECT count(*) FROM returned s WHERE s.work = w.number) +
    (SELECT count(*) FROM halted s WHERE s.work = w.number) +
    (SELECT count(*) FROM done s WHERE s.work = w.number) +
    (SELECT count(*) FROM finished s WHERE s.work = w.number) +
    (SELECT count(*) FROM written s WHERE s.work = w.number) +
    (SELECT count(*) FROM put_in s WHERE s.work = w.number) +
    (SELECT count(*) FROM questions s WHERE s.work = w.number) +
    (SELECT count(*) FROM answers s WHERE s.work = w.number) +
    (SELECT count(*) FROM pauses s WHERE s.work = w.number) AS records,
    (SELECT count(*) FROM moments s WHERE s.work = w.number) AS moments,
    (SELECT count(*) FROM ran s WHERE s.work = w.number) AS ran,
    (SELECT count(*) FROM measured s WHERE s.work = w.number) AS measured,
    (SELECT count(*) FROM contents s WHERE s.work = w.number) AS contents,
    (SELECT coalesce(sum(length(CAST(content AS BLOB))), 0) FROM contents s WHERE s.work = w.number) AS content_bytes,
    (SELECT count(*) FROM results s WHERE s.work = w.number) AS results,
    (SELECT coalesce(sum(length(CAST(result AS BLOB))), 0) FROM results s WHERE s.work = w.number) AS result_bytes,
    (SELECT count(*) FROM back s WHERE s.work = w.number) AS backs,
    (SELECT coalesce(sum(length(CAST(back AS BLOB))), 0) FROM back s WHERE s.work = w.number) AS back_bytes,
    (SELECT count(*) FROM given s WHERE s.work = w.number) AS given,
    (SELECT coalesce(sum(length(CAST(given AS BLOB))), 0) FROM given s WHERE s.work = w.number) AS given_bytes,
    (SELECT count(*) FROM spent s WHERE s.work = w.number) AS spent,
    (SELECT count(*) FROM pinged s WHERE s.work = w.number) AS pinged
  FROM works w
)
SELECT * FROM per ORDER BY records DESC LIMIT 6;

-- The days from the first moment of work 672 to its latest, with the rounds, the calls' results and the pings it had.
SELECT (max(time) - min(time)) / 86400000.0 AS days,
  (SELECT count(*) FROM rounds WHERE work = 672) AS rounds,
  (SELECT count(*) FROM results WHERE work = 672) AS results,
  (SELECT count(*) FROM pinged WHERE work = 672) AS pinged
FROM moments WHERE work = 672;

-- The works whose readings of the CI hold the most tests, with the bytes of the tests' units and names.
SELECT t.work, count(*) AS tests, sum(length(CAST(n.unit AS BLOB)) + length(CAST(n.name AS BLOB))) AS name_bytes
FROM timed_tests t JOIN test_names n ON n.test = t.test
GROUP BY t.work ORDER BY tests DESC LIMIT 3;

-- The works whose calls are kept in the most bytes, each as the call's name and input.
SELECT work, count(*) AS calls, sum(length(CAST(what AS BLOB))) AS bytes FROM halts GROUP BY work ORDER BY bytes DESC LIMIT 3;
