# Letting only checked works into a lot, and keeping a check whose works beneath did not all land

#2269 asks whether either would let Whitefoot merge more works an hour. This file keeps what the engine's records of
26 to 28 December 2026 say, and what a model fitted to them gives. No run was started for it.

Whom it serves: #2269, the lines under decision `a-waiting-work-is-checked-on-top-of-the-lot-being-checked` that cite
it, and whoever proposes another order of the merge queue. Where: `research/`. When it is removed: with those lines.

## Answer

- **Only checked works into a lot ("gate")**: not worth it. Of 88 lots, 5 were formed with a work whose check had
  passed among others whose check had not. None of the 18 failed lots but one would have been avoided. In the model it
  changes merges by between -7% and +4%.
- **Not cancelling a check when a work beneath does not land ("keep")**: not worth it. All 14 checks that ended on top
  of a lot that failed in `proof.yml` failed too, 12 of them in the Lean module the lot failed in. In the model it
  changes merges by between 0 and +3%, and by less than 0.1 an hour in every case.
- **Checking a work on main alone once a lot that failed has spoiled its unfinished check ("alone after")**: not worth
  it now. 18 of the 30 times this happened the work was in the next lot within about a minute. In the model it changes
  merges by between 0 and +7%, by more than 0.1 an hour in one case of ten.

## Data

Whitefoot, 2026-12-26 03:55 UTC, when the engine that mended the checks before the turn started (launch 70), to 12-28
19:59: 88 lots, 18 of them failed, 115 works merged in 64 hours. "Check" below is the run of `proof.yml` on a waiting
work. The tables read, each entry's time being that of the latest row of `moments` with `place` at or before its `at`:

- `written` and `contents`, blocks `precheck` and `lot`: each check asked, on which works, and when it was withdrawn,
  replaced or followed; each list of a lot.
- `writes`, block `precheck_run`: the verdicts of the checks not followed. `timed` and `timed_jobs`, source
  `precheck`: the checks that ended, followed ones too.
- `lot_checks`, `merges`, `main_conflicts`, `kept_time.turn`: verdicts of lots, landings, and when each work waited.
- `contents` of `check` and `precheck_run`: the first module after `✖` in each part, for which Lean module failed.

## What the item says, checked

- From 12-26 00:00, 21 works failed a lot. As their lot was formed 17 had no recorded verdict, 4 were known to have
  failed. The overseer counted 17 and 3 of 20, before the last one.
- "None had passed" does not hold: #2116 (failed 12-28 09:45) had passed at 08:01, on the main before; and the checks
  of #2011 (failed 08:12) and #2116 (failed 12:43) passed on main alone while their lot was being checked.
- 8 of the 21 were first in their lot, so failed on main alone; 2 of those 8 failed in `gate.yml`, which no check
  before the turn runs. Of the 13 others, #2162 failed on main alone too, and #2225 (13:30) failed in the same module
  without the work beneath it; #2011 and #2116 (12:43) passed alone, so fail only together with others; #1855 failed
  in `static`. The other 8 cannot be told.
- The six checks cancelled at 12-28 19:12 had run 28, 16, 13, 11, 3 and 0 minutes, of the 50 one takes. They were not
  nearly done. All stood on #2225, which failed the lot.
- 35 checks that had run a minute or more were withdrawn or replaced, after 16 minutes at the median; 10 after more
  than 25.
- A check took 49 minutes at the median on 28 December and 33 before, on one machine; the same workflow for a lot is
  divided over up to 8 and took 14 to 49. A check begun while a lot is checked seldom ends before it: 6 passed and 13
  failed before their work's turn, 96 were followed into it, and 107 were never started, nearly all because the work
  did not merge onto the lot.

## Checks on top of a lot that fails

54 readings of a check that ended, from 12-26 00:00:

| Works beneath | passed | failed |
|---|---|---|
| all landed | 30 | 6 |
| a lot that failed in `proof.yml` | 0 | 14 |
| a work that failed in `gate.yml` alone (#2023) | 1 | 0 |
| none: main alone | 3 | 0 |

The commit checked holds the failing work, so it fails with it. The modules agree: the 5 checks on the lot #2116
failed at 15:16 all failed in its `Fixtures.AccumulatedForms`; the 4 on the lot #2151 failed at 11:22 all in its
`ConcurrencyProof.CalleeAccumulates`; the 2 on the lot #2001 failed all in its `OwnProofs.NodeAcceptance`. The check
of #2225 at 12:18 failed in the lot's `Fixtures.MemberCopies`, and in a module of its own besides. The first of #2241
failed in the module of #2151, also beneath it; that of #2151 at 08:00 was not compared. Two of these works, #2241 and
#2011, were then checked on main alone and passed. So a check kept to its end says the lot failed, which is known, and
puts off the check on main alone that the engine asks as the lot fails.

## The lots the gate would have changed

| Lot formed | Works | Passed before | What the gate would have done |
|---|---|---|---|
| 12-27 12:09, again 12:39 | #280 #2193 #2115, all landed | #280 | two works land a lot later |
| 12-28 01:40 | #2026 #2130 #2223, all landed | #2223 | two works land a lot later |
| 12-28 12:44 | #2011 #2225, #2225 failed | #2011 | #2011 lands at once: the one failure avoided |
| 12-28 13:30 | #2151 #2011 #2201 #2235 #2116, the first four landed | #2011 | three works land a lot later |

In the other 17 failed lots no waiting work had passed, so the gate lets in what enters today. This follows from the
times above: a lot that passes ends before the checks begun beside it, and one that fails makes them worthless.

## The model

`checked-works-first-replayed.py` plays a queue under each rule with the same drawn works. Times of checks, lots and
rework are drawn from those above. Four numbers are fitted so that today's rule gives what 28 December showed (34
merges in 20 hours, 1.7 an hour; 1.25 lots an hour; 12 of 25 lots failed): 10 works in the project's hands, one in
four failing by itself, one pair in 20 failing together, one pair in 7 in conflict. Case 0 gives 1.80 merges, 1.17
lots and 40% failed. A run on works that did not all land counts as one on main alone only once all of them have; until
then "keep" lets it end on them, and every other rule drops it, as the engine replaces it.

`proof.yml` on a lot's earlier commits (#2099) has run since 12-28 16:58. The three lots that failed after it took 44
to 46 minutes, and a passing one about 40, so the other cases let a failed lot take 8 minutes more than a passing one;
case 0, 45.

Merges an hour, 60 draws of 100 hours each; the standard error of a difference is 0.00 to 0.03:

| Case | today | gate | keep | both | main alone | alone after |
|---|---|---|---|---|---|---|
| 0. 28 December before #2099, 10 works | 1.80 | +0.06 | +0.02 | +0.10 | +0.07 | +0.03 |
| 1. the same with #2099 | 2.51 | -0.08 | 0.00 | -0.09 | +0.08 | +0.01 |
| 2. as 1, 20 works | 2.77 | +0.11 | +0.09 | +0.12 | +0.36 | +0.19 |
| 3. as 1, more failures | 1.83 | +0.02 | +0.02 | +0.05 | +0.20 | +0.05 |
| 4. as 1, fewer failures | 3.25 | -0.23 | 0.00 | -0.26 | -0.01 | -0.01 |
| 5. as 1, fewer conflicts | 2.76 | +0.01 | +0.02 | 0.00 | +0.21 | +0.05 |
| 6. as 1, all failures caused before the work came | 2.51 | -0.07 | +0.03 | -0.09 | +0.28 | +0.03 |
| 7. as 1, all failures caused after | 2.51 | -0.08 | 0.00 | -0.09 | -0.17 | 0.00 |
| 8. as 1, 2 new works an hour | 1.93 | -0.01 | 0.00 | 0.00 | +0.01 | +0.01 |
| 9. 26 and 27 December, 10 works | 4.42 | -0.24 | -0.01 | -0.20 | -0.04 | 0.00 |

- Under the gate, in case 1, failed lots fall from 44% to 38%, but lots grow smaller, which costs more. Since #2099 a
  failed lot costs little time, and the works before the failing one land.
- No rule leaves a work out for good. In case 1 the longest time from first wait to merge is 24 hours, under
  the gate and today alike.
- The checks take 1.4 places at once today, 1.7 under the gate and 2.2 under both, so formal checks would hardly wait
  for them. GitHub is near its limit without that: the jobs the engine read ran at most 112 at once on 12-28 before
  #2099 was on and 121 after, against 120; 19 of the 1,272 jobs since waited over a minute, the longest 109 s, and
  none of the 11,817 before it that day.
- Letting works whose check failed on such a lot wait for their check on main alone, putting them last, or putting
  works that passed first: between -0.04 and +0.07 in every case.

## Checking on main alone

"Main alone" checks a waiting work without the lot being checked, so nothing that happens to that lot spoils or
cancels the check. It is the one rule with a real gain in some cases (up to 13%), but it loses 7% where failures come
from what lands after the work began to wait, takes 3.3 places instead of 1.4, and is what the decision above turned
down. Which case holds cannot be read: a commit's failure does not say which landed work caused it. #2005 found one
failure in four of the first kind (`research/queued-works-against-new-main.md`).

## Checking on main alone after a lot failed

Today a check that ended failed on works that did not all land is followed by one on main alone, while one that had not
ended is asked again on the next lot. "Alone after" would check on main alone in both. The records show 30 checks, each
stopped unfinished as the lot it stood on failed:

- 18 times the work was in the next lot within about a minute, which leaves a check on main alone no time.
- 3 times it left the queue before any lot took it in: #2167 at once, #2237 after 18 minutes and #1995 after 38.
- 8 times it was still waiting when the records end, 5 of them spoiled at 12-28 19:12 or later. What the rule would have
  done there cannot be told.
- Once, #2225 waited 76 minutes from 11:28 and then failed its lot. A check on main alone begun at 11:28 might have
  sent it back before that. The gate would have avoided the same failure.

So the rule would have avoided at most one of the 18 failed lots. In the model it gains with 20 works in hand (+0.19),
where works wait longer, and is lower in no case by more than 0.01. It is the one to look at first if works come to
wait through several lots: the count to repeat is the one above, of spoiled checks whose work the next lot does not
take in.

## What bounds the merges

About 40 works began to wait for the first time in the 20 hours of 28 December, and 84 in the 32 hours before: 2 to
2.7 an hour. No order of the queue merges more than come (case 8). Conflicts sent works away from the queue more often
than failed checks did: 97 stays ended at a landing without merging, most for a conflict, against 14 for a failed lot.

## Limits

The model knows no works put first by hand, no failure of another workflow than `proof.yml`, and no fault of a
machine. It draws failures and conflicts at random, while real ones come in groups of works on the same files.
Differences under 0.1 are within what those leave out. The records hold no reading of a cancelled check, so whether
one would have passed is inferred from those that ended on a failed lot.
