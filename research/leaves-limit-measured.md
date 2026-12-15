# Stopping a cell that left the same versions undealt with, return after return (item 1243)

Question: how many returns in a row of one cell, each asking for no call and each leaving the same versions of what
runs it undealt with, with nothing new coming to it, may the work let pass before it waits for the owner instead of
entering the cell again, and does that number hold a cell that is working?

This is exploratory: no rejecting criterion was written before the replay. The number three is chosen, not measured. The
replay says which recorded works the rule would have held, so that the owner sees what it costs.

Data: the engine's store on 2026-12-15: 45,196 started runs of works 1 to 1285. The query is
`leaves-limit-measured.sql`, run through the `query` tool. The whole store at once did not finish, so it ran in slices of
at most 200 works (1 to 199, 200 to 399, 400 to 499, 500 to 599, 600 to 799, 800 to 899, 900 to 953, 955 to 999, 1000 to
1199, 1200 to 1299), and for work 954, whose slice did not finish either, with the candidate starts limited to runs 1300
to 1380 (a line `AND run BETWEEN 1300 AND 1380` in `cand`). The same query with three rows at most, the text it had before
it counted a fourth, read the whole of work 954 and found there only run 1339 with a row of three and run 1326 with a row
of two.

The query follows the walk's rule (`Walk::left_to_the_limit`) term by term: a run that asked for calls is passed over,
a run told to hand in what it had or one that did not leave every one of the blocks ends the row, a version put in to a
round counts as told, and the owner's letting the cell go on cuts the row. It compares the version a run was told of with
the one the entering starts from by their places, and the walk compares them by meaning, a version written over another
that changes nothing in meaning being no new data: every row the query counts is a row of the walk, which may count a
longer one, so the counts below are lower bounds. It reads the recorded causes and bases and is not the walk run over
the store, and the real history after a hold would have gone another way, so each count says whether the work would
have stopped at least once. It reads a cause as text, `{"Changed":{"block":"<name>",...}}`: of
the 97,781 changed causes in the store, 97,781 begin so (the query is in the section at the end).

## The case that shows the fault

Work 954 (the architect of a project), cell `K1`, runs 1262 to 1372. `K1` returned runs that dealt with `happened`,
`talks` and `architects` but not with `owner_waits`, so each return left `owner_waits` at the same version. Runs 1315,
1326 and 1339 were entered for `owner_waits` alone, with nothing new to it, and each was followed by five to ten runs
that only asked for calls. No limit of the flow covered this: the limit of returns counts sends back, the limit of runs
counts ways round, and the limit of calls counts runs that deal with nothing and ask for calls.

| runs of `K1` | runs | rounds | spent |
|---|---|---|---|
| all, 1262 to 1372 | 57 | 74 | $9.40 |
| 1339 to 1353, the entering the rule holds and the runs after it | 8 | 15 | $1.20 |
| 1355 to 1363, entered for new `happened` and `architects` | 5 | 5 | $0.90 |

At three the rule holds the entering of run 1339 (its three earlier returns that asked for no call left `owner_waits`
at the same version), which would have saved $1.20, 13% of the spend of the stretch. It does not hold runs 1355 to 1363:
those were entered for new versions, and a new version is something new for the cell. Most of the spend of the stretch
is runs that only asked for calls, which the limit of calls does not stop while each asks for a request new to its
row; that is for another item.

## What the rule would hold

An entering is counted where all its causes are changed blocks. Its row is the cell's finished runs before it, newest
first, that each had every one of those blocks among its causes and started from the same version of it as this entering
would; a run that asked for calls is passed over, and a hurried run or a run that left another version ends the row.

| row at the entering | cell | enterings | works | where (work:run) |
|---|---|---|---|---|
| 3, none has four by the query | `D1` (deep research, engineer flow) | 2 | 2 | 817:35, 818:32 |
| 3, none has four by the query | `K1` (architect flow) | 1 | 1 | 954:1339 |
| 2 | `D1` | 3 | 3 | 503:45, 817:21, 818:6 |
| 2 | `R2` | 2 | 2 | 4:18, 6:17 |
| 2 | `K1` | 1 | 1 | 954:1326 |
| 2 | `R1` | 1 | 1 | 486:5 |

At three, no entering of `I1`, `R1`, `R2`, `T1` or `P2` is held. Each of the two held `D1` enterings would wait once for
the owner to let the cell go on. At four no entering of the records is held, run 1339 of work 954 included: it has a row
of exactly three, so a count of four gives an upper bound and stops none of the case that shows the fault.

## The rule with no number, not taken

A rule with no count would hold every entering for versions the cell's last return left, unless that return dealt with
a `*_words` block (the cell answering the owner first). It would hold enterings that split their work in earnest:
`T1` of work 238 (run 184), `T1` of work 770 (run 64) and `I1` of work 63 (run 61) were each entered again for versions
the cell's last return left, after that return dealt with one block (`head`, `code` or `plan_doubts`) and left the
others, and the entering dealt with them. Dealing with the owner's words is also not marked in the flow: the
architect's `talks` is no `*_words` block. So the rule counts returns, not words.

## The check of the form of a cause

```sql
SELECT count(*) AS changed_causes,
       sum(CASE WHEN j.value LIKE '{"Changed":{"block":"%' THEN 1 ELSE 0 END) AS block_first
FROM started s, json_each(s.because) j
WHERE j.value LIKE '{"Changed":%'
```

On 2026-12-15: 97,781 changed causes, 97,781 of them with the block first.
