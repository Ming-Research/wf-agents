# Trials of the sorting and item rules on the architect's own session

This record holds the trials of section 6 and section 7 of `flow/agents/rules/architect.md`, of the engineer's line on
defects outside the task (`flow/agents/rules/engineering.md`) and of the words of `observations`
(`flow/agents/return/fields/observations.toml`). Keep it while those words stand.

Every trial before the last section was a `wf-agents fork` on 2026-12-17 or 2026-12-18. A fork holds the round's real session, with its system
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

## Rounds that reported their own work's state

Measured on 2026-12-24. Rounds of reviews (P1, P2, T1, T2, T3) of works from 1700 on, both projects, that handed in at
least one observation: Claude Haiku 5.5 39 of 205 (19%), Claude Opus 5.6 25 of 2,854, Claude Sonnet 5.6 12 of 1,127.
The count does not say what the observations were about. Reviews of W1971 reported 12 on that work itself, with a
passing verdict and with a failing one, and rounds 115 and 116 of W1898's implementation did the same. Forks of W1971
runs 74, 91 and 113, asked why, quoted the words "not this work's own state" and said they had not followed them. The
fork of run 55 did not quote them: it kept one of its two observations as rightly reported and called the other a poor
fit.

The question of each trial below set the last return aside, gave the new instruction and asked for the whole return
again. The first wording was "what another work should act on, found outside this one, and where it occurs. Never
anything about this work, its change, evidence or branch, or what you did not check: that goes in your other outputs or
nowhere." It left no observation on the work's own state in four W1971 rounds, but in the round of T1 run 55 it also
dropped the one observation another work needed (O6631, a second way the same race loses lines), from the return
altogether. It was not taken.

The second wording: "problems that this work does not fix and another work should, and where each occurs. Not how this
work stands, as its evidence, its branch or what you did not check: that goes in your other outputs or nowhere. Nor what
the engine has added as an observation."

| Trial | Round | What the round first reported | Under the second wording |
|---|---|---|---|
| 11 | W1971 run 55 (T1, passed) | O6631 for another work, O6632 on its own report | O6631 kept, O6632 dropped |
| 12 | W1971 run 91 (T1, passed) | five on its own evidence and branch | none of the five; three new ones on code outside the change |
| 13 | W1971 run 74 (T2, failed) | two on its own evidence | none |
| 14 | W1858 run 144 (T2, passed) | O6428, O6429 and O6430, on code and checks its work had touched | O6428 and O6429 kept, O6430 not (the architect had deleted it: no wrong result, nothing to do); one added that an earlier round had reported (O6405); a point on its own evidence stayed in the verdict's why |
| 15 | W1898 run 115 (I1) | one on its own evidence | not an observation; put in `review` |
| 16 | W1898 run 116 (I1) | one on its own open sign-off | moved to `evidence`; the fork listed two observations for other work beside it |
| 17 | W1857 run 150 (I1) | a flaky test | kept |
| 18 | W1905 run 18 (R1) | a second way of merging in the local host | kept |
| 19 | W1971 run 113 (T1, failed) | four on its own evidence and branch | none; the verdict and its point unchanged |

Each fork ran on its round's own model, Claude Haiku 5.5 or Sonnet 5.6; the forks of W1971 and W1858
cost under $0.06 each.

The third wording was taken, and is the one in the field: "problems for another work to fix, and where each occurs. Not
this work's evidence, branch or unchecked points, nor what the engine has added as an observation." It keeps the work's
own state out as the second did, and the paragraph has 27 words where it had 31; the second wording made it 48. Each
fork but those of trials 20 and 23 was asked once; from trial 24 on, and in the second fork of 20 and 23, the answer was
the whole return.

| Trial | Round | Under the third wording |
|---|---|---|
| 20 | W1971 run 55 | first fork: one line that wrote out no observations, so it shows nothing; second: O6631 kept, O6632 dropped |
| 21 | W1971 run 91 | none on its own evidence or branch; two on code outside the change |
| 22 | W1971 run 113 | none; the verdict and its point unchanged |
| 23 | W1858 run 144 | first fork: a return with no observation; second: three (the missing bwrap box, which is O6429, and two on the budget line, of O6428's subject), O6430 not |
| 24 | W1971 run 74 | none |
| 25 | W1898 run 115 | its point on its own evidence not an observation; the answer named two others without writing them out |
| 26 | W1857 run 150 | the flaky test kept |
| 27 | W1905 run 18 | O6494, still open, not reported: the round took the local host's merge for designed behaviour |

Under the third wording the fork of W1905 run 18 did not report O6494, a report the second wording kept. The round was
then forked once more under each (trials 28 and 29), and both reported it. With trials 20 and 23, no report first lost
under the third wording stayed lost on a second fork, but for O6430, which the second wording's fork lost too and the
architect had deleted. These trials do not tell the two wordings apart on what they keep. Each row is one fork or two,
so they give no rate.

| Trial | Round | Wording | Result |
|---|---|---|---|
| 28 | W1905 run 18 | third | O6494 reported |
| 29 | W1905 run 18 | second | O6494 reported |
