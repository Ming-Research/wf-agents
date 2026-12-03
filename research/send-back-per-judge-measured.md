# Stopping a work by one cell's send-backs in a row (item 663)

Question: which of two counts of the send-backs that stop a work for the owner stops the works that go round without
end, and lets the others run to the merge? Compared on the engine's recorded works: the count on main, where all the
ways round of one cell, whoever sent it back, are added and the work stops at 5 (`limits.runs`); and the count in this
change, where the sends of one sender cell in a row are counted for that sender alone, a pass of that sender starts its
count anew, and the work stops at the 3rd (`limits.runs` = 3).

Rejecting criterion, written before the measurement: the new count is rejected if work 401, whose implementation was
sent back five times by five different reviews, each mended in one round, stops under it, or if any of works 143, 214,
293 and 70, each held by one judge saying no round after round, does not stop under it.

Data: the engine's store on 2026-12-03: 663 works, of which 255 have a send, and 16,294 finished runs. The query is
`send-back-per-judge-measured.sql`, run through the `query` tool.

## How a send and a row are counted

A send is a finished run of a cell after the receiving cell that wrote a version of a block the receiver watches, with
`matters` and not empty (the engine's own reading, which also looks at the value of a choice and at what its writer
saw, is finer; the store keeps the two columns used here). The 44 rows of receiver, sender and block are taken from the
`watches` and `outputs` of the engineer flow's cell files: 14 for the judges and the cells that doubt the plan, 3 for
the tests `T4` writes, and 27 for the plan's writers (nine pairs of three blocks). A sender's run that dealt with nothing is passed over. A run of the receiver that had a reason from
before it ends every row of both counts. The owner's letting a cell go on is not read, so each count says whether the
work would have stopped at least once.

The old count at a send is the number of the receiver's finished runs since its last run with a reason from before it
that were ways round and dealt with something; it stops at 5 or more. The new count at a send is the number of the
sender's finished runs in a row, newest first, that wrote a send, since that same run; it stops at 3 or more.

## Results

| | works |
|---|---|
| with a send | 255 |
| stop under the old count (5 together) | 57 |
| stop under the new count (3 from one sender) | 38 |
| stop under both | 29 |
| stop under the old only | 28 |
| stop under the new only | 9 |
| stop under neither | 189 |

By receiver, works that stop under the old and the new count: `I1` 35 and 33, `R1` 25 and 9, `D1` 3 and 1, and `T1`, `T2`
and `T3` 1 and 1 each, for the 7 times in a row `T4` wrote `tests`. Each other receiver stops no work.

By sender under the new count, works that stop and the longest row: `M1` (the check before merge) 14 works, 7; `T2` (test
review) 12, 12; `T4` (adversarial testing) 8, 14; `P1` (plan review, receiver `R1`) 6, 4; `I1` (plan doubts) 2, 26 for
receiver `R1` and 1, 3 for `D1`; `R2` (better way, receiver `R1`) 2, 4; `T1` (code review) 1, 6; `T4` (tests, each of
receivers `T1`, `T2` and `T3`) 1, 7. `T3` (design review), `P2` (tree review) and `I2` (merge conflicts) stop no work.

The works the item names, with the longest row under each count:

| work | the pair with its longest new row | new | old |
|---|---|---|---|
| 401 | `I1` sent back by `M1` | 1 | 5 |
| 143 | `I1` by `T2` | 7 | 6 |
| 214 | `I1` by `T4` | 14 | 16 |
| 293 | `I1` by `T2` | 12 | 11 |
| 70 | `I1` by `T2` | 4 | 3 |

Work 401 does not stop under the new count (no sender has more than one send in a row) and does stop under the old,
where its row is 5, as it did. The other four stop under the new count at a sender's third send. The criterion does not
reject the new count. Work 70 does not reach 5 on the old count, and stops on the new.

## What the replay does not say

- It is a replay of records made under the old count, on a reading of a send that is coarser than the engine's. It says
  which works have a row that long, not what the works would have done had the owner been asked sooner.
- The owner's letting a cell go on is not read, and a pending run is taken as a way round. A send that comes with a
  version written by a person at the same time would be no way round.
- The 57 and the 69 works where the owner let a cell go on (item 663's background) are not the same count: that one also
  holds the limit of calls, which the data cannot tell apart.
- The change lets the 28 works that stop under the old count only run on past the point where the old count stopped
  them. Whether the 9 that stop under the new count only were rightly held was not looked at one by one.

## The check by verdicts alone

The verdict blocks alone, with none of the rules for what ends a row (second statement in the `.sql` file), give works
with three `no` in a row for `M1` 16 (longest 7), `T2` 12 (24), `T4` 8 (14), `P1` 9 (4), `T1` 1 (8) and `T3` 1 (3). The
two counts agree where a judge's row was never cut: `T4` 8 works and a longest row of 14, `T2` 12 works. They differ where the replay ends a row,
because the receiver ran for a reason from before it (a person's word, a new head of the main branch): `M1` 14 against
16, `P1` 6 against 9 (and 0 for `D1`), `T3` 0 against 1, the longest `T2` row 12 against 24 and `T1` 6 against 8. For work
143 that is 7 against 24: of its runs of `I1`, 26 ran for the owner's answer to one of its questions and 4 for a new
plan, which end a row. The replay also counts what a
verdict cannot: the plan doubts of `I1` (2 works for `R1`, 1 for `D1`), and the better way of `R2` (2 works).
