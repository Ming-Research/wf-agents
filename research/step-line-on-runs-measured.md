# What the line of the individual runs says of three steps said slower

Whom it serves: the decision `the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit`, which cites it
for judging a step past the line of the individual runs of its history as well as past the line of the commits' medians.
It is removed with that decision.

## The question

Three observations say a step became slower: O2243 (`lint` format), O2417 (`rust` linking of `driver all`) and O2470
(`lint` format). Were they real? Does a line drawn from the individual runs of the history, taken as well as the line of the
commits' medians, leave them unsaid? The proposal is rejected if a step the rule said that the line of the runs would not
say turns out to be a real slowing; the records hold no such step (all three observations are in question).

## How it was measured

On 6 December 2026 the fast runs of the step on the machine `14900k` were read from the engine's `timed` and `timed_steps`
tables, grouped by the commit of main they stood on, oldest first, with the order the runs came in (their reading number).
`research/step-line-on-runs-measured.py` replays `steps_slower` (`crates/driver/src/timed.rs`) after each run, as the engine
asks it after each run it keeps: once as the rule is on main, once with the line of each prefix of commits the larger of
the line of the commits' medians and the line of the runs of those commits. The first run after which a step is said, and
its before, after and line, are printed. It computes the rule's arithmetic on the recorded runs: it is no run of the
engine's code.

## What it gave

The replay on main's rule says the same steps the engine said, at the figures the observations hold; that is the
independent evidence that the data is the engine's:

| Observation | Step | The replay of main's rule | The observation |
|---|---|---|---|
| O2243 | `lint` format, from c56d4fd66 | before 1058, after 1343, line 1220 ms | 1.1, 1.3, 1.2 s |
| O2417 | `rust` linking `driver all`, from 9bda2ed16 | before 359, after 424, line 413 ms | 0.4, 0.4, 0.4 s |
| O2470 | `lint` format, from 643b205cf | before 1058, after 1606, line 1565 ms | 1.1, 1.6, 1.6 s |

With the line of the runs as well, the replay says nothing of either step over the whole history, O2243's included.

Why: the runs of one commit swing far more than the commits' medians. The format step took 122 and 1557 ms in turn within
the runs of 9bda2ed16 alone, and 25 to 2897 ms over the history; linking took 308 to 493 ms. The line of the runs
before 643b205cf is 2.9 s for the format step (430 runs), and before 9bda2ed16 it is 480 ms for linking (149 runs),
against the later medians of 1.6 s and 0.42 s.

What the numbers do not say: why the format step alternates between about 0.12 and 1.55 s from run to run. That it is
not the machine's busyness is a guess: neighbouring readings of the same commit alternate in turn, as of two kinds of
run rather than of a busy and an idle hour.
