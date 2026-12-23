# Letting a work that main keeps sending back merge first

The evidence behind `[merge_first]` of `flow/engineer/flow.toml` and decision `a-work-main-keeps-sending-back-merges-first`. It serves whoever changes those numbers, and is removed with the mechanism.

The question: once a work's content is done, main moving under it can send it back to a conflict again and again. When is that bad enough that the project's other works should stop merging until it has?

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

- **Ten** takes only the worst cases, which is where stopping every other merge is worth its cost.
- **From the code review's pass**, not from all three reviews: the design review of #766 never passed, so a count that waits for all three would never have started for the work that needed it most. A work whose conflicts came mostly before its content was done is left alone (#930 had 33 in all and fewer than six after the pass).

The two hours that a work merges first for is chosen, not measured.

## Not waiting at any conflict

The overseer tried 27 branches against each other on the day it wrote the item: of 351 pairs, 51 conflicted. Were any conflict to make one work wait for the other, the works running together would fall from 27 to about 14, while most conflicts happen once and are cheap to resolve.
