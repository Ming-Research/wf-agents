# How long a work's summary takes to read what covers the work's whole life, from every run and from the tally

For: whoever judges the decision a-works-summary-reads-its-whole-life-from-the-tally, and whoever changes again where
the summary reads what it spent, its first round, its rounds sent back and each cell's runs that finished.
Kept: until the summary reads these from somewhere else again, git keeping it.
Written: 2026-12-07.

## What was timed

The summary is read again at every change of a work. Before the decision it worked out what covers the work's whole
life from every run of the work and every call beside the rounds: `runs(kept)`, which reads each run with its rounds,
calls and end, and `spent_beside_rounds`, which reads every keep-warm ping and fork (crates/web/src/works.rs). After the
decision it reads the same numbers from the tally, which the driver keeps for each work and catches up with the entries
added since its last change (`WholeLife::of`, and crate `driver`, `history::Tally`).

Both readings were timed in the same test, one after the other, on the same work:

- **The old reading**: `whole_life_read`, the test's copy of what the summary did before the decision, which the tests of
  the decision hold equal to the new reading.
- **Of it, the calls beside the rounds**: `spent_beside_rounds` alone.
- **The new reading**: `WholeLife::of`, given a tally already caught up.
- **The tally caught up with one more round**: what the driver does at each change of the work, timed after one more
  round was added. This was paid at each change before the decision too: the tally was kept already, and the decision
  added to what it keeps.
- **Of it, the rows of runs that only ask for calls**: `decide::streaks_after`, which the catching up calls once a run
  has finished, timed alone on the same records just after.
- **The tally read from the first entry**: what the driver does once, when it holds a work anew.

The work is one of the flow that never ends (the test flow `endless`), grown round by round in the proportions the
study of a work's copies took from the largest work of the owner's store (research/work-copies-measured.md): each round
a run of its own, started from the latest version of the request; the round, a try and its measures; a call and its
result in six rounds of ten; the return, with its spend and a text of 3,062 bytes handed in; the finish, writing a text
of 2,427 bytes; one version of the request written from outside, and a second in three rounds of ten; a keep-warm ping
in one round of eight; and a moment for each entry. That is 6.5 entries of the records a round. The work was read at
1,000 rounds (6,501 entries of its records) and at 10,000 rounds (65,001 entries).

Each time is taken by the clock (`std::time::Instant`). The old reading was taken 7 times at 1,000 rounds and 3 times at
10,000; each other reading 7 times, but the tally read from the first entry, taken once. The test fails on purpose to
say what it read, which is how a run of CI gives it back. It ran in the project's CI (`ci.yml`, on the runner `14900k`),
in the test profile `ci`: the workspace's crates unoptimized and built with debug assertions, their dependencies at
opt-level 3. Other runs share the machine, so one reading can differ by several times between runs
(research/test-times-measured.md).

## The runs

The code that took the numbers is `summary-from-the-tally-measured/study.patch`, which applies to fa6370ff1 (the work's
summary as the decision made it, with the bar read from its span). It was run on a branch of its own, deleted after;
none of it is in the code that is kept. It converts the texts it puts into a work with `.into()`, so that it applies also
where the work keeps them shared, and allows the lint that finds those conversions useless here.

- Run 1: CI run 47824956901, commit 387400fc6: the patch without the timing of the rows of runs that only ask for calls.
- Run 2: CI run 47825627096, commit ae7589948: the patch.
- Run 3: CI run 47826342162, commit ae7589948 again, after run 2 had ended.

The runs were taken one after the other, never two at once.

## What was read

Milliseconds, the median of each run, in the order of the runs:

| reading | 1,000 rounds | 10,000 rounds |
|---|---|---|
| old reading | 115.8, 102.9, 113.9 | 11,221.5, 6,905.5, 6,369.0 |
| of it, the calls beside the rounds | 0.053, 0.055, 0.053 | 0.693, 0.510, 0.499 |
| new reading | under 0.001 in each run | under 0.001 in each run |
| tally caught up with one more round | 7.6, 8.8, 8.7 | 58.8, 36.5, 35.9 |
| of it, the rows of runs that only ask for calls | not read, 8.4, 8.4 | not read, 36.5, 36.1 |
| tally read from the first entry (one reading) | 33.0, 35.8, 31.9 | 424.2, 324.5, 340.1 |

The samples of the old reading at 10,000 rounds were 7,242.8, 11,395.7 and 11,221.5 in run 1; 6,652.1, 6,905.5 and
8,112.5 in run 2; 6,369.0, 6,213.4 and 6,649.7 in run 3. The test prints times to the thousandth of a millisecond: the
first sample of the new reading was 0.002 to 0.005 ms in each run, and every later one 0.000 or 0.001.

## What follows

- The old reading took about a tenth of a second at 1,000 rounds and 6 to 11 seconds at 10,000, at every change of the
  work. It grew 56 to 97 times for ten times the rounds. That it grows faster than the rounds is worked out from the
  code, not measured apart: for each run it numbers the version of the request the run started from, and the numbering
  (`Records::number`) lists every version of the block each time.
- The new reading took under a microsecond at both sizes: it reads what the tally holds, and the time of the first
  round.
- What the decision moved to the tally is paid as the tally catches up. In runs 2 and 3 the catching up of one more
  round took 8.7 to 8.8 ms at 1,000 rounds and 35.9 to 36.5 ms at 10,000, and `decide::streaks_after` alone took about
  as long at each size: the rest of the catching up was under 0.5 ms at both. So the catching up grows with the work
  through `streaks_after`, which the tally called before the decision too. What the tally itself reads for one more
  round is held to the same count of entries on a long history as on a short one by the test
  `one_more_round_reads_as_many_entries_on_a_long_history_as_on_a_short_one` (crates/driver/src/history.rs). Why
  `streaks_after` grows is not measured. A guess: it reads the records through the index the deciding code keeps of
  them, which, built with debug assertions as this profile builds it, is held at each reading to an index built anew
  (`brought_up`, crates/decide/src/index/kept.rs); a build without debug assertions would show it.
