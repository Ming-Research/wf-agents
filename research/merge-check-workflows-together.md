# How long the check before a merge took on Whitefoot, one workflow after the other, read on 2026-11-29

Whom it serves: decision `the-check-before-the-merge-is-the-full-workflows-once`, whose reason it records, and whoever
next judges the check's time. It is kept until the check's way of running the full workflows changes again.

## The question

How long did the check before the merge take on Whitefoot while the engine ran its six full workflows one after the
other, and how long would it take with the six running together?

## What was measured

From the engine's records, over the checks of Whitefoot works that began from 2026-11-25 00:00 to 2026-11-27 00:00 UTC
(queries: `merge-check-workflows-together.sql`, run through the engine's `query` tool on 2026-11-29).

1. The time of each round of the check: 78 rounds. Sorted, the 39th and 40th are 23.6 and 23.7 minutes, so the median is
   23.65 minutes; the middle half is 22.9 to 24.9 minutes. Each round includes the engine's other steps of the check, and
   a round that ended early on a red job is among the shortest (8.1 to 16.0 minutes).
2. The workflows' own times are not in the records (only each job's). Taking the longest job of each workflow as a lower
   bound of the workflow's time, in the 62 checks that ran all six workflows: the sum of the six has a median of 20.2
   minutes (15.2 to 24.8), and the largest has a median of 7.0 minutes (5.7 to 10.7; 7.8 at the 95th place).

## What it says, and what it does not

- The first number is the check's time before the change, one workflow after the other: 23.65 minutes for 78 rounds, near
  the 23.3 minutes of 38 checks that the owner gave in the item. The sum of the longest jobs, 20.2 minutes, is the
  workflows' time less what each run takes beside its longest job.
- The records hold no check that ran the workflows together, because the engine never did. The 7.5 minutes (p90 8.1) the
  owner gave for the six running together is the owner's own measurement and is not in the records. The records agree
  with it only as a floor: the largest of the longest jobs is 7.0 minutes at the median, so the check cannot take less
  than that, and 7.5 is a little above it.
- After the change, the same queries over the checks that began after the build is installed give the time of the check
  together; that is the measurement that confirms or corrects the 7.5 minutes.
