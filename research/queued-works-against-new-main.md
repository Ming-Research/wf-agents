# Which queued works fail on the new main alone

For item #2005. Read on 2026-12-24 from the engine's records of Whitefoot (`lot_checks`, `timed`, `timed_jobs`, the
`check` block of each work, whose lot manifest names the works a commit holds); nothing was run for it. It stays while
the design tree or an open item cites it.

## Question

Four red lots of that day each named one work. Would that work have failed checked alone on main, or only together with
the works queued before it?

## Data

All four failed in `proof.yml`, job `Lean model and proofs`.

| Work | Commit found red holds | Passed `proof` before the lot on main | Fails on | Verdict |
|---|---|---|---|---|
| #1043 | main 4b6f1ddf3 + #1043 | 36f5d16e3 | 4b6f1ddf3 | alone |
| #1876 | main 5141c8370 + #1876 | c5285e963 | 5141c8370 | alone |
| #1870 | main 5141c8370 + #1870 | c5285e963 | 5141c8370 | alone |
| #1965 | main 4b6f1ddf3 + W1945 + W1867 + #1965 | a7c528000 | the three works | with W1867 |

For #1965: `SerialAbove.lean` of W1867 calls a lemma whose premise #1965 had changed (run 51640823769). Main with
#1965 and without W1867 passed `proof` (run 51643730774, commit 56c769b70).

## When each could have been found

`merges` and `moments` give the times (UTC). Main 4b6f1ddf3 landed at 16:13 (W1962, W1954, W1881, W824) and main
5141c8370 at 19:04 (W1945, W1867, W1984, W1904). The next lot was given the turn within seconds of each landing.

| Work | Waiting | Cause of its failure | Alone on the main of that time | Alone on top of the lot then being checked |
|---|---|---|---|---|
| #1876 | 16:14 to 19:04 | `FrameRows.lean`, which W824 changed (inferred: not run on 4b6f1ddf3) | would fail from 16:13 | the same |
| #1870 | 16:14 to 19:04 and on | `SerialBackProof.lean` of W1867 | fails only from 19:04, when it was already in the turn | would fail from 18:25, on top of the lot that landed at 19:04 |
| #1043 | in the lot given the turn at 16:15 | not traced | main 4b6f1ddf3 came as it was given the turn | no: its failing run took 22 minutes and the lot before had 17 left |
| #1965 | in the turn with W1867 | W1867's use of its lemma | no | no |

## Conclusion

A check of each queued work alone on the current main would have found one of the four (#1876). A check on top of the
lot being checked, its red held until that lot lands, would have found two (#1876, #1870). Neither finds a failure that
needs a work still queued, or serves a work given the turn as soon as main moves.

## Limits

One day, one project, four lots. No schedule was replayed. #1870 is the least sure: the lot under it took 38 minutes
from the start of its check to its landing (18:25 to 19:04), its own `proof.yml` run 2268 s, the day's red `proof.yml`
runs 1007 to 2132 s but one of 269 s, and a red with no failed test is run a second time before it counts.
