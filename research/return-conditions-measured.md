# Returns sent back for the rules of what a return holds

For: the owner and the agents of item #374, who decide whether the rules of what a cell's return holds are made from
the flow's definition and given every round, and whoever reads the design tree's decision that cites it. Kept while a
decision of the design tree cites it; a later count of the same queries is added to it under its own date, or put in a
file of its own.

Measured on 2026-11-25 by read-only queries on the engine's store, which then held 9,224 rounds (11-10 to 11-25).

## Question

How many returns the engine sent back because a return broke a rule of which blocks it holds: a block the cell must
hand in every time and left out (`NotHandedIn`), a value that stands with nothing but some blocks (`NothingBut`), a
block not the cell's (`NotAnOutput`), and a failing verdict with no points (`NoPoint`); and whether leaving out a block
the cell must hand in goes with how far back in the session the cell was told its blocks.

A per-round rule would be rejected if the misses did not depend on where the list was told: if a run whose session
was told the cell's blocks in that same run missed as often as one told earlier.

## Counts

A return sent back is a row of `given` whose JSON starts with `SentBack`; each element is one fault.

```sql
WITH sb AS (SELECT g.work, g.run, g.given FROM given g WHERE g.given LIKE '{"SentBack"%')
SELECT count(*) AS all_sendbacks,
       sum(given LIKE '%NotAnEntry%') AS with_not_an_entry,
       sum(given LIKE '%NotHandedIn%') AS not_handed_in,
       sum(given LIKE '%"NotHandedIn":{"block":"deep_needed"}%') AS r1_deep_needed,
       sum(given LIKE '%NoPoint%') AS no_point,
       sum(given LIKE '%NotAnOutput%') AS not_an_output,
       sum(given LIKE '%NothingBut%') AS nothing_but
FROM sb;
```

| Returns sent back | All | With a line of `tree_entries` that names no entry | `NotHandedIn` | of it, R1's `deep_needed` | `NoPoint` | `NotAnOutput` | `NothingBut` |
|---|---|---|---|---|---|---|---|
| Count | 492 | 93 | 142 | 118 | 19 | 6 | 1 |

Of the 399 returns sent back for anything but `tree_entries`, at least 142 (36%) left out a block the cell must hand
in every time; 118 of those (30% of the 399) were R1 leaving out `deep_needed`, in 118 runs of 85 works, each the
run's first return. Every one of those 118 runs then handed in `deep_needed` = `no`.

Dated by `moments.time` of the round, in the machine's local time, the store holds no send-back on 2026-11-16, one on
11-15 and none on 11-17: a count of 15 on 11-16 is not in this store.

## Where the list was told

A run's first round fills the part `outputs` (the cell's blocks, with the mark "hand it in every time") only where the
session lacks it: `filled` holds `{"Part":{"part":"outputs",...}}` for it. Runs with a write, in works whose rounds
record parts:

```sql
WITH pw AS (SELECT DISTINCT f.work FROM filled f WHERE f.filled LIKE '%"part":"outputs"%'),
r AS (SELECT DISTINCT s.work, s.run, s.cell FROM started s JOIN pw ON pw.work = s.work
      WHERE s.cell IN ('R1','P1','T1','T2','T4','I1')
        AND EXISTS (SELECT 1 FROM filled f WHERE f.work = s.work AND f.run = s.run AND f.round = 1)
        AND EXISTS (SELECT 1 FROM writes w WHERE w.work = s.work AND w.run = s.run)),
t AS (SELECT r.cell,
        EXISTS (SELECT 1 FROM filled f WHERE f.work = r.work AND f.run = r.run AND f.round = 1
                AND f.filled LIKE '%"part":"outputs"%') AS told_outputs,
        EXISTS (SELECT 1 FROM given g WHERE g.work = r.work AND g.run = r.run
                AND (g.given LIKE '%NotHandedIn%' OR g.given LIKE '%NothingBut%' OR g.given LIKE '%NotAnOutput%'
                     OR g.given LIKE '%unknown field%')) AS missed
      FROM r)
SELECT cell, told_outputs, count(*) AS runs, sum(missed) AS missed FROM t GROUP BY cell, told_outputs;
```

| Cell | Told in the run: runs | missed | Told earlier in the session: runs | missed |
|---|---|---|---|---|
| R1 | 150 | 5 (3.3%) | 518 | 112 (21.6%) |
| P1 | 158 | 0 | 428 | 5 (1.2%) |
| T1 | 162 | 3 (1.9%) | 360 | 8 (2.2%) |
| T2 | 133 | 5 (3.8%) | 376 | 6 (1.6%) |
| T4 | 35 | 0 | 122 | 4 (3.3%) |
| I1 | 142 | 0 | 1196 | 1 (0.1%) |

R1 misses six times as often when its blocks were told earlier in the session. The other cells' misses do not depend
on it. What sets R1 apart is not measured here: its later entries answer a review or a better way, and its task names
the plan's blocks but not `deep_needed` where the answer is no. Which words led it there is for a fork of one of the
118 rounds to bear out (`docs/testing.md`, 27).

## A judge's pass written with points

How often a judge that passed also wrote its dialogue in the same run (`writes`, value `yes`, the dialogue not empty):
P1 0 of 333, P2 0 of 261, T1 10 of 467, T2 0 of 325, T3 0 of 301, T4 1 of 61.

## The fork of 2026-11-27

Which words led R1 to leave out `deep_needed` was traced by forks of W448 run 6 round 1, an R1 round sent back for
leaving out `deep_needed` that had handed in `plan_owner` alone, made on 2026-11-27 with `wf-agents fork`. Three
guesses were written down beforehand and not told to the forks: (G1) the block list, with its mark "hand it in every
time", was told long before in the session; (G2) R1's task, where the answer is no, names only `plan_owner`,
`plan_agent` and `acceptance`; (G3) R1's words for answering a review name only the plan and the dialogue.

- Asked which sentences of the session's messages say which blocks a return is to hold, the fork quoted for its cell's
  returns only the sentence of the session's first message on blocks marked "hand it in every time"; nothing in the
  later message that entered R1 again for the review says it. This bears out G1. Asked again to quote them for the
  round's own return, the fork was stopped by the service's safety check, so G2 and G3 have no answer of their own.
- Given at the end of that round's message the drafted part "## What this return holds", with the lines "`deep_needed`
  (hand it in every time): in this return, changed or not." and "With `deep_needed` `yes`, the return holds nothing but
  `found`.", and asked to hand in that return again, a fork from the same moment handed in `deep_needed` (`no`, with
  its reason), `plan_owner`, `plan_agent` and `acceptance`, and dealt with `plan_review`.

One round, two forks that answered: this bears out G1 for that round and shows the drafted part read as meant there;
it measures no rate.

## The size of R1's list and of its rules, 2026-11-27

Counted on 2026-11-27 in the message of a round of R1 of W374 (run 104, round 1), as the engine stored it in the
work's rounds directory (`104-1.message.md`): the characters from the line `## What this cell returns` to the line
before `## Your task`, without the blank lines at the end. The rules part is the one the change of item #374 builds for
R1 from `[hands_in]` of `flow/agents/return/return.toml`: the heading, its two lines and the sentence after them.

| What R1 is sent | Characters |
| --- | --- |
| The list of its blocks, with the words of each (once a session) | 4,615 |
| The rules of what its return holds (every round) | 235 |

So sending the whole list every round would send about 4,400 characters more each round than sending the rules alone.
The question to the owner gave the list as about 2,600 characters, an estimate; this count replaces it.
