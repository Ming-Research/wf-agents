# Whether the limit of calls should count the runs that ask something new (item 1309)

The limit of calls counts a cell's runs in a row that each dealt with nothing and asked for calls, and stops the cell at
the first run past the line of its history. A run that asks a request of `query`, `look`, `version` or `act` that no run
of its row asked before is not counted, and ends the counted row (decision
`the-limit-of-calls-is-the-line-of-the-cells-history`). So a row in which every run asks something new is never stopped,
however long. Work 954 (the architect of a project), cell `K1`, ran 57 runs from 1262 to 1372 on 2026-12-15 for $9.40;
50 of them dealt with nothing and asked one or two calls each, in rows of 4, 3, 6, 10, 5, 6, 12 and 4 runs, and none
was stopped. K1's line, recorded with each return of the stretch, was 9 (`returned.calls_allowed`, from 238 to 241 rows
of its own).

Two questions, each with the comparison that answers it and the criterion that rejects, written before anything below
was read.

## 1. Were K1's two longest rows idle?

The rows 1292 to 1312 (10 runs) and 1339 to 1361 (12 runs) are the two that a count of every run at K1's line would have
stopped. A fork of the round that ended each (runs 1312 and 1361) lists each return of its row: the tool and request,
what the result gave, whether the request needed the result of the return before it, and whether it asked again what an
earlier result of the row had answered.

- A return is idle where it asks again what an earlier result of its row already answered, or where it is the third or
  later try at one question whose earlier tries each gave nothing.
- A row is a loop where at least half of its returns are idle.
- Rejecting criterion: counting the runs that ask something new is rejected for these rows if neither is a loop, since a
  stop there would hold work that was going somewhere. It stays a candidate if either is a loop.

The same lists say how many returns of each row asked only what did not need the result before it, and so could have
been asked one return earlier. This part is exploratory: no criterion is set for it.

## 2. What would a count of every run stop, across the store?

`calls-rows-counted-whole-replayed.sql` reads every row of runs that each dealt with nothing and asked for a call,
counted whole, with each run's spend. `calls-rows-counted-whole-replayed.py` draws, for each cell of each flow, a line
by the rule of decision `a-line-comes-from-the-history-of-its-kind` from all its rows in the store (its own rows where
there are at least 19, else every row of its flow), and does the same for each row's spend. Two ways are compared under
the same conditions:

- (b) the length of the row: a row stops at its first run past the length line;
- (d) the spend of the row: a row stops at the first run that takes its spend past the spend line.

For each: how many rows it stops, how many a week, how many of those were ended by a run that dealt with something, and
the spend of their runs after the stop.

- Rejecting criterion: a way is rejected if it would stop more than three rows a week across the store, unless at least
  one row it stops is a loop by part 1's test, or was ended by a run that dealt with nothing. Three a week is chosen,
  not measured: each stop is a wait for the owner, or for the architect while the owner's switch is on.

Limits of the comparison: a line drawn once from every row of the store is not the line each return recorded, which
grows with the history; a work that was stopped would have gone on another way after the stop; and the lettings go are
not read, so a row the limit stopped is counted whole. Which runs asked something new is kept in a table hidden from
agents, so today's count is not replayed.

## Results

Data: the engine's store on 2026-12-15, read through `query`; the rows the query gave are in
`calls-rows-counted-whole-replayed/rows.txt` (793 works, 5,616 rows, 17,388 runs, $14,721.10 of their spend), and
`python3 -I research/calls-rows-counted-whole-replayed.py` prints every count below from them. Two forks, of the rounds
of work 954 that ended runs 1312 and 1361, answered part 1; they cost $2.53 and $2.87, the session's cache having
expired over four hours before.

### 1. K1's two longest rows

The stretch of work 954 holds 57 runs of `K1`: 50 dealt with nothing and asked one or two calls, 7 dealt with
something. The rows are 4, 3, 6, 10, 5, 6, 12 and 4 runs, each but the last, still open, ended by a run that dealt with
something. The stretch ran under the launch of the engine at commit c8e66e99ed, which holds the count of requests new to
the row (PR840).

- Runs 1292 to 1312, twelve returns: not a loop. The row dealt with observations of items 1239 and 1068 and the
  owner's words on item 1013. Nine of its ten calls needed the result of the return before. None asked again what an earlier
  result had answered; four sent again a request the engine had refused, each changed by the reason given. About five
  returns went to the engine's refusals: a `look` with a wrong pair of fields, one batch of acts refused three times for
  three different faults, each said alone, and a talk naming a wait that the engine did not take as saying why only the
  owner could clear it, which three returns tried to mend.
- Runs 1339 to 1361, twenty returns: a loop by the test. The first fourteen returns dealt with one wait, a stop after a
  provider's safety refusal, that no act of the architect could clear. The engine sent back each return that dealt with
  the block of waits, as the stop still stood, and the one return that dealt with nothing and asked for no call
  (`DealtWithNothing`, kept in `given` of the run's second round). The only return taken was one that asked for a call,
  so the cell asked one each time: the `look` of its first return again four times, and twice a `tell` to the overseer
  in other words, a request new by its text as the engine compares requests. In the fork's own words, the looks were there only so that the return had a call. The
  loop ended when the overseer cancelled the stop. Its eight runs, 1339 to 1353, cost $1.20. The last four runs dealt with
  observation 4300, each needing the result before it.

Since then, PR845 (merged 2026-12-15 18:47 UTC) no longer sends a return back for a stop no act touches, and PR861
holds the entering of run 1339, which was for the block of waits alone after three returns had left it
(`leaves-limit-measured.md`).

By part 1's criterion, counting the runs that ask something new stays a candidate: the second row is a loop.

Batching, the exploratory part: of the returns that did work, all but two needed the result of the return before. One
call each was not what made the rows long.

### 2. The whole store

| way | rows stopped | a week over 4.5 weeks | a week over the last 3 | ended by a hand-in | ended by a run that dealt with nothing | spend held after the stop |
| --- | --- | --- | --- | --- | --- | --- |
| (b) length | 48 | 10.7 | 15.3 | 41 | 7 | $385.22 |
| (d) spend | 97 | 21.6 | 30.0 | 90 | 4 | $1,091.36 |

Three rows of (d) were still open. The seven rows of (b) that a run dealing with nothing ended were each ended by a run
that asked the owner a question (a row of `questions` with that run); the four of (d) were not read. `K1`'s line drawn
from all its 310 rows is 11 runs, against 9 recorded with the returns of the stretch.

On the two rows of part 1: (b) stops runs 1292 to 1312 at the recorded line of 9, holding the run that dealt with
something, and not at 11. It stops runs 1339 to 1361 after its twelfth run at 11, holding only the run that dealt with
something, and after its tenth at 9, holding runs 1359, 1361 and 1363, the work on observation 4300. At either line it
stops the row after its loop had ended. (d) stops neither row.

By the letter of part 2's criterion neither way is rejected: (b) stops the row that part 1 found a loop, and each way
stops rows ended by a run that dealt with nothing. Both exceptions were written to keep a way that stops a row that is
not work, and neither holds in that sense: the loop row is stopped only after its loop ended, holding only work, and the
seven rows of (b) ended with a question to the owner. The criterion was worded too loosely to decide; the counts above
are what the choice rests on.

### 3. The send-back of a return that dealt with nothing

Of works 900 and later, 43 runs had a round sent back for dealing with nothing and asking for no call. The run then
finished having asked calls and dealt with nothing in 18 (`I1` 9 of 27, `R1` 3 of 8, `K1` 4 of 4, `L1` 1 of 1, `T2` 1
of 1), dealt with something in 21, and asked the owner a question in the other four. The query:

```sql
WITH sb AS MATERIALIZED (
  SELECT g.work, g.run, g.round, part('given', 'given', g.rowid, 1, 200) AS head
  FROM given g WHERE g.round > 1 AND g.work >= 900),
dn AS (SELECT DISTINCT work, run FROM sb WHERE head LIKE '{"SentBack":%DealtWithNothing%')
SELECT s.cell, count(*) AS runs,
       sum(CASE WHEN f.dealt_with = '[]' THEN 1 ELSE 0 END) AS then_dealt_nothing,
       sum(CASE WHEN f.dealt_with = '[]' AND EXISTS (SELECT 1 FROM halted h WHERE h.work = f.work AND h.run = f.run
                AND h.who IS NULL) THEN 1 ELSE 0 END) AS then_asked_calls,
       sum(CASE WHEN f.dealt_with <> '[]' THEN 1 ELSE 0 END) AS then_dealt_something
FROM dn JOIN started s ON s.work = dn.work AND s.run = dn.run
LEFT JOIN finished f ON f.work = dn.work AND f.run = dn.run
GROUP BY s.cell
```

Whether those calls were asked only to have a call, as in part 1, is read for `K1` alone.

Which of the returns sent back wrote blocks. The return itself is kept in `back`, which `query` does not give. But what
stood of a return sent back is carried into the next one, and a return that asks for calls holds only what stood before
it (`fold` in `crates/decide/src/run.rs`; `crates/decide/tests/all/run/completing.rs`, lines 1 to 4). So the blocks in
`writes` of such a run are those of the return sent back or of the return that completed it. Of the 43 runs, 30 wrote
blocks:

| The run then | Runs | Wrote blocks | Wrote none |
|---|---|---|---|
| dealt with something | 21 | 20 | 1 (`Q1`) |
| asked the owner a question | 4 | 4 | 0 |
| asked calls, dealing with nothing | 18 | 6 | 12 (`K1` 4, `R1` 3, `I1` 3, `L1` 1, `T2` 1) |

For the six runs that asked calls, the blocks are those of the return sent back, since a return asking for calls writes
nothing. For the 24 that dealt with something or asked a question, the completing round was told to return only what
was listed, so the blocks are most likely those of the return sent back; that is not verified. Three of the twelve that
wrote nothing and asked calls (`I1`) were sent back for an uncommitted or unexplained file as well. The query:

```sql
WITH sb AS MATERIALIZED (
  SELECT g.work, g.run, g.round, part('given', 'given', g.rowid, 1, 200) AS head
  FROM given g WHERE g.round > 1 AND g.work >= 900),
dn AS (SELECT work, run, min(round) AS r FROM sb WHERE head LIKE '{"SentBack":%DealtWithNothing%' GROUP BY work, run)
SELECT dn.work, dn.run, s.cell, f.dealt_with,
       (SELECT group_concat(w.block || ':' || w.matters || w.empty, ' ') FROM writes w
        WHERE w.work = dn.work AND w.run = dn.run) AS wrote,
       (SELECT count(*) FROM halted h WHERE h.work = dn.work AND h.run = dn.run AND h.who IS NULL) AS calls,
       (SELECT count(*) FROM questions q WHERE q.work = dn.work AND q.run = dn.run) AS questions,
       (SELECT part('given', 'given', g3.rowid, 1, 160) FROM given g3
        WHERE g3.work = dn.work AND g3.run = dn.run AND g3.round = dn.r) AS sent_back_for
FROM dn JOIN started s ON s.work = dn.work AND s.run = dn.run
LEFT JOIN finished f ON f.work = dn.work AND f.run = dn.run
ORDER BY dn.work, dn.run
```

## Reading

- Counting every run that asks for calls would stop about fifteen rows a week, each of which ended in work, and would
  stop the one loop found only after it had ended. Bounding a row by its spend stops twice as many and not that loop.
- The one loop found was made by the engine: the cell had no return the engine would take but one asking for a call.
  Its cause is mended (PR845) and its entering held (PR861). No row in which a cell kept asking new things of its own
  accord, gaining nothing, was found; one that changes its words each time would still not be stopped by the limit of
  calls.
- These are readings of the store on one day, of a static line, and of two forks, not a measurement of a rule in use.
