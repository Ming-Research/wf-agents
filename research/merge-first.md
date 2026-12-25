# Letting a work that main keeps sending back go first in the merge queue

The evidence behind `[merge_first]` of `flow/engineer/flow.toml` and decision `a-work-main-keeps-sending-back-merges-first`. It serves whoever changes that number or the rule, and is removed with the mechanism.

The question: once a work's content is done, main moving under it can send it back to a conflict again and again. When is that bad enough to act on, and how? The first rule stopped the project's other works from merging until it had, for at most two hours, chosen and not measured. Today it leads the next lot and holds nobody (the last section says why).

## Conflicts for each work

The overseer counted them from the engine's records before this was built, over the 14 days before, for engineer works that had any activity: a conflict is a round whose message says main "was not merged into the work's branch". These figures are the overseer's report and were not counted again here.

- Whitefoot: 259 of 632 works conflicted with main, 760 times in all. 112 of them conflicted once, 7 at least ten times, 5 at least fifteen.
- The rounds that conflicted cost $1,488; with the implement rounds that followed them, at most $3,165, or 16% of what those works spent. This is an upper bound: the rounds hold implementation that was due anyway.
- The worst work (#766) had conflicted 64 times and had cost $536. The same upper bound for wf-agents was about 4%.

## Conflicts after the content was done

The review of the plan counted these, from each run's kept take-in (`rounds/<work>/<run>.main.json` of the engine's data), joined to the work's records; the review counted 27,347 take-ins and 1,455 conflicts. They were not counted again here.

Works with at least this many conflicted take-ins after their code review first passed (`review_ok = yes`):

| conflicts | 3 | 5 | 6 | 8 | 10 | 15 | 20 |
|---|---|---|---|---|---|---|---|
| works | 94 | 35 | 20 | 7 | 6 | 3 | 2 |

The six with at least ten are all Whitefoot's: #766 (38), #494 (32), #490 (16), #1650 (13), #927 (12) and #895 (11).

- **Ten** was chosen to take only the worst cases, which is where stopping every other merge is worth its cost. Nothing is stopped now; ten is kept from the old rule and has not been weighed again.
- **From the code review's pass**, not from all three reviews: the design review of #766 never passed, so a count that waits for all three would never have started for the work that needed it most. A work whose conflicts came mostly before its content was done is left alone (#930 had 33 in all and fewer than six after the pass).

## Not waiting at any conflict

The overseer tried 27 branches against each other on the day it wrote the item: of 351 pairs, 51 conflicted. Were any conflict to make one work wait for the other, the works running together would fall from 27 to about 14, while most conflicts happen once and are cheap to resolve.

## The queue standing empty for a work that is not in it

Measured on 25 December from the engine's records of Whitefoot: the tables `written` (block `merge_first`), `merges`, `main_conflicts` and `kept_time` (each work's stretches of the turn). Times of a record are those of its moment in `moments`. Merges within 5 s count as one lot.

Four works had merged first until then. Three had merged, and the fourth (#1855) was 14 minutes in.

| work | not in the merge queue after it began to merge first | no lot checked meanwhile | lots merged between its tenth latest conflict and its beginning |
|---|---|---|---|
| #1800 | 51 min | 37 min, 10 works waiting | 42 |
| #1802 | 13 min | none: a lot was already being checked | 50 |
| #1770 | 50 min | none: a lot was already being checked | 73 |
| #1855 | over 8 min | from the lot before until works were put first by hand | 32 |

So one lot that merges brought a conflict to these works, the worst there are, about one time in five (40 conflicts over 197 lots, between 1 in 7 and 1 in 3 for each). A conflict is seen only as a run starts, so one may stand for several lots. A project checks one lot at a time, so a work that leads the next lot can have main moved under it only by the lot being checked as it arrives, whether or not others are listed behind it.
