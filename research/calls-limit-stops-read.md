# What the stops at the limit of calls were (item 1183)

Question: of the runs the limit of calls stopped (a cell's runs in a row that each dealt with nothing and asked for
calls, at the line of its history plus one), which were honest work and which went round with nothing new; and would
each of three ways of judging that a run brought something new have stopped them? The three ways:

1. the run asked a request, of a reading or acting tool, that no earlier run of its row asked;
2. the same, but a request the tool refused does not count;
3. the run was given a result that no earlier run of its row was given, a view's times left out.

Rejecting criterion, written in the work's `found` before anything was read: a way is rejected if it stops no idle run
that today's rule stops, or if it stops an honest run the owner let go on.

Data: the engine's store on 2026-12-15 (UTC), read through `query`; and three forks of the rounds that ended the rows,
each asked to list the requests its returns made and what each result gave it. A fork holds what its round saw, so it
reads the requests and results, which the store hides from agents.

## The stops

A stop is not a halt of its own: the walk works out that the cell waits, and the records keep only the owner letting
the cell go on (`let_go`). So a stop is read as a letting go that came after a row of at least two runs of the cell
that each dealt with nothing and made a call, counted back to the latest run that did not or the latest letting go:

```sql
WITH pairs AS (SELECT DISTINCT work, cell FROM let_go),
runs AS MATERIALIZED (
  SELECT f.work, s.cell, f.run, f.at,
    CASE WHEN f.dealt_with = '[]' AND EXISTS (SELECT 1 FROM halted h WHERE h.work = f.work AND h.run = f.run
      AND h.who IS NULL) THEN 1 ELSE 0 END AS ao
  FROM finished f JOIN started s ON s.work = f.work AND s.run = f.run
  JOIN pairs p ON p.work = f.work AND p.cell = s.cell)
-- for each letting go: the row before it (runs with ao = 1 after the latest ao = 0 run and the latest letting go),
-- the row after it up to the next ao = 0 run, and calls_allowed of the cell's latest return before it
```

49 lettings go followed such a row, from 2026-11-23 to 2026-12-15: 29 of the implementation cell `I1`, 7 of the test
review `T2`, 6 of the plan review `P1`, 2 of the architect's `K1`, 1 of its `L1`, and one each of `T3`, `T4`, `R2` and
the study flow's `R1`. 47 rows are exactly the line their cell's latest return recorded plus one, or the flow's 40
before lines were drawn; two (`I1` of works 380 and 526) are longer than that line.

After each letting go, the cell handed something in: every one of the 49. Outside `I1` it did so after 0 to 7 more
runs that only asked for calls (`K1` 7 and 4, the study's `R1` 4, `P1` at most 2, `T2` at most 1, the others none).
`I1` took 0 to 65 more. No work in the store stands at this limit now or was cancelled at it: the longest row still
open is 13 runs of `I1` (work 851, line 20).

By the works' own course, then, none of the 49 stops was a run going round with nothing new. Whether some of the long
`I1` rows were waste is not known: work 526 ran 85 such runs of `I1` in a row (runs 58 to 296, $217.07), was let go
four times, then handed in its doubts on the plan, and merged. Its fork gave no answer (it wrote nothing and cost
nothing), so its requests were not read.

## The requests of three stops

- Work 954, `L1`, runs 546, 548, 551, 556 and 559 (line 4, stopped after 559): five returns, ten calls (`look` twice,
  `query` six times, `version` once, `act` once). No request repeated an earlier one word for word. Every return asked
  at least one thing not asked before in the row. One question (what the latest `policy_change` holds) was asked three
  ways: a query that found no row, a `version` refused because the cell is not given that datum, and a query whose
  values were null. Each was a new request after the one before failed.
- Work 1089, `T2`, runs 80 to 96 (line 5, stopped after 94, handed in at 99): seven returns, twelve queries. No word
  for word repeat. The first return's two queries both failed (a value over 64 KB); the second corrected them; every
  later return brought new facts about older test runs. One query fetched a part of a result already seen, by a wrong
  offset, beside two new queries in the same return.
- Work 954, `K1`, the twelve returns before the letting go at place 2488 (line 11): one call each, `look` eight times
  and `act` four times. The same batch of acts was sent four times, each changed after the engine refused one of its
  acts, the fourth made; one `look` was refused (`after` without `oldest`) and asked again corrected. No word for word
  repeat.

## The three ways on these rows

| way | `L1` (954) | `T2` (1089) | `K1` (954) |
| --- | --- | --- | --- |
| 1. a request new to the row | every return new: no stop | every return new: no stop | every return new: no stop |
| 2. as 1, refused requests not counting | every return new: no stop | return 1 counts; no row of 2 | returns of a refused act or look count; at most 2 in a row: no stop |
| 3. a result new to the row | every return new: no stop | every return new: no stop | every return new (each refusal says another reason): no stop |

The second part of the criterion rejects none of the three ways: none stops these three honest rows. The first part
cannot be applied: the history holds no stop that was idle, so no way can be shown to keep one. The data do not choose
between the three ways.

## Reading

- Today's rule stopped 49 rows, and the work's course shows none of them idle. Of the three whose requests were read,
  each asked something new in every return, and the new rule stops none of them.
- What looks like a repeat in these rows is a request changed after a refusal or an empty result. A word for word
  repeat was not seen.
- The protection the new rule keeps, a stop where a cell asks again what it asked already, guards against a loop the
  history has not shown. A loop that changes its request each time and gains nothing would not be stopped by any of
  the three ways that look at requests, and the history has not shown one either.
- The line of a cell's history rose where its rows grew: `T2`'s line was 3 on 2026-12-12 and 5 on 2026-12-15.

These are readings of the store on one day and of three forks, not a measurement of what the new rule will stop.
