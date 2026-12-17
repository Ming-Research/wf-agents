# Trials of the sorting and item rules on the architect's own session

This record holds the trials of section 6 and section 7 of `flow/agents/rules/architect.md`, of the engineer's line on
defects outside the task (`flow/agents/rules/engineering.md`) and of the words of `observations`
(`flow/agents/return/fields/observations.toml`). Keep it while those words stand.

Every trial was a `wf-agents fork` on 2026-12-17 or 2026-12-18. A fork holds the round's real session, with its system
prompt, model and effort; every tool is refused. The question gave the new sections as replacing the old ones, so the
session read both. The architect's trials forked W953 run 3227 round 1 (the architect of wf-agents, Claude Opus 5.5,
438,677 tokens, read from the cache whole). The observations given are those of `summary.md`, with their whole texts,
and the items were wf-agents' items not ended at the time.

## The architect sorting a week of observations

The reference is the overseer's grouping in `summary.md`: wf-agents' 183 observations the first sorting marked `new`
make about a dozen topics.

| Trial | Words | Observations | New items | Into items that exist | Repeats | Deleted | Cost |
|---|---|---|---|---|---|---|---|
| 1 | first draft | 93 (12-15 to 12-17) | 19 topics, a debt and a performance item | 2 | 15 | 1 | $0.70 |
| 2 | first draft | 90 (12-11 to 12-14) | 14 topics, 2 own items, debt, performance | 6 | 2 | 4 | $0.62 |
| 3 | topics few and broad | the 183 together | 8 topics, 1 own item, debt, performance | 8 | 20 | 5 | $0.89 |
| 4 | final | the 183 together | 9 topics, 2 own items | 4 | 14 | 8 | $0.91 |

The first draft let each half come to 16 to 21 items, many with one observation. Saying that topics are few and broad,
with examples, and adding an item for a topic only where no topic's item can take it, brought the week to 11.

In the final words untidy code and guesses at speed go into their topic's item. Trial 4 still made one topic of the
engine's untidy code (30 observations, its engineer to be asked how to split it).

## The architect on the observations the first sorting ignored

84 observations the first sorting marked `ignore` (up to 12 of each kind), with three that the engine holds a machine's
measurements by (O4021, O3635, O3570).

| Trial | Words | New items | Into items | Repeats | Deleted | Cost |
|---|---|---|---|---|---|---|
| 5 | first draft | 4, a debt and a performance item | 2 | 6 | 23 | $0.53 |
| 6 | final | 5 topics, 1 own item | 21 | 8 | 31 | $0.89 |

The deleted observations were a begun work's own design points, works' states, choices of sessions, and faults
already mended. In trial 6, O4021, whose fault was mended by hand but whose fix in code had not merged, was to be taken in
only once that fix merges. O3635 and O3570 were deleted, because the measurement they hold was retired.

## The architect on seven made-up cases

Trial 7, final words, $0.23. The cases are a fault only inferred, a flaky test with an item of its topic not begun, a
large design the owner asks for, a red main with a three-line fix, another project's request, an item likely too large,
and a log fault seen. Every answer was as the words mean:
- the inferred fault went into a topic item, marked as a guess;
- the owner's design became one item kept whole;
- the red main got an item of its own;
- the large item was kept whole, for its engineer to ask how to split it.

## Engineers

| Trial | Round | Question | Answer | Cost |
|---|---|---|---|---|
| 8 | W1387 run 63 | its three observations (O4888, O4889, O4890) under the new `observations` words | all three dropped: the work's own state and its own change | $1.52 |
| 9 | W1473 run 202 | O4902, a defect in the file the item changes, under the new line | fix, with what the fix touches and a test | $3.69 |
| 10 | W1091 run 194 | O4091, a defect in the stream reader the item changes | fix | $0.53 |

A fork of W1349 run 220 was refused: its session runs on Codex, which forks only at a session's end. The caches of
trials 8 to 10 had expired, which is why those cost more.
