# Measuring the whole rebuild once per merge: cost and swing on the build machine

Written on 3 December 2026 for #635, before anything was measured. The section "What was measured" is added after the
run and changes nothing above it.

#635 asks that the whole rebuild (`docs/fast-checks.md`: the single-thread seconds to bring every library and test
program up to date after one private function is added to the lowest crate) be measured after each merge to main, and
that each library and test program be compared with its own history, so that the merge that makes one of them grow is
named at once. `ci/whole_rebuild.py --lowest` measures it. What was not known:

1. What one measurement costs where its build directory is kept from one merge to the next: bringing the directory to
   the merged commit, the measured build, and the build that puts the directory back.
2. How much the numbers swing between measurements of one commit on the build machine (the eight runners labelled
   `14900k`), with the machine's other jobs running, and under the machine's gate (`runner/measure-gate.sh`), which
   holds every other job off while it times.
3. How large the changes that real merges made are, beside that swing.

## How it is measured

One run of the measure workflow (`.github/workflows/measure.yml`), asked for as the measurement `rust-build` on a
commit whose `measure/rust-build` runs `research/whole-rebuild-per-merge.py` instead; that commit is not kept. The
script is kept as the record of how the numbers were taken. All builds use the profile `ci`, `CARGO_INCREMENTAL=1`, a
build directory in memory (`/dev/shm`, as the measure workflow keeps its scratch), and `whole_rebuild.py --lowest
--core 2`, which holds the measured build to processor 2 with one job. Every number is single-thread seconds (user
plus system time of the processes), as `whole_rebuild.py` counts them, except where it says "by the clock".

The second measurement, below, is taken in the same way, by the script as it is now; the first was taken by the script
as it was at commit 92eca52b9.

The build machine has no measurement gate installed: a first run on 3 December (run 47065293937) did its prepare phase
and failed at the step that times, which needs the gate, and kept none of its numbers. So everything is measured in the
prepare phase, without the gate, and the script prints a summary and ends with 1: the workflow keeps only what a
failed step printed, and the engine then gave its last 4,000 bytes. The repeats under the gate are not made.

- Replay, in the prepare phase, with the machine's other jobs running: a checkout and a build directory of their own
  are made at an older commit of main, built from nothing with the tool's wrappers, and measured; then the checkout is
  moved to each later commit of main in turn (its first parents, oldest first, at most 20 in all, none older than
  74753118e, the first with today's build settings) and each is measured, as a job run after each merge would. Each
  measurement is one run of `whole_rebuild.py`: it brings the directory up to date on every core, checks that a second
  build compiles nothing, adds the private function, builds on one core, puts the file back and builds again on every
  core. Its processor seconds and its seconds by the clock, all four builds together, are the cost of one merge's
  measurement.
- Repeats without the gate, in the prepare phase: the newest commit measured again up to 15 times, nothing changed.
- With each measurement: the machine's load average of one minute before, and how many runner jobs were running
  (`Runner.Worker` processes) before.

A unit is one compile of a library, a test program or another program of the workspace, with the links it ran. The
swing of a number over the repeats of one commit is (largest - smallest) / median.

## The criterion, written before the measurement

The proposal: measure once per merge, without the machine's gate, one measured build each time, in a directory kept
from merge to merge, and judge each unit and the total against their own history.

1. The proposal is rejected for its swing if, over the repeats without the gate, the swing of the total is above 5 in a
   hundred, or more than one in ten of the units whose median is 0.5 s or more swing by more than 10 in a hundred. A
   merge that adds the most code seen in the last week (one to three thousand lines to the largest crate) adds about 2
   to 5 in a hundred to that crate, and such a swing would hide it. Where it is rejected, the next ways are judged by
   the same rule: the median of three measured builds without the gate (from the repeats, three after another), then
   one build under the gate.
2. The proposal is rejected for its cost if one merge's measurement takes more than 5 minutes by the clock at the
   median of the replay: the busiest hours merged about once every 3 minutes, and measurements would fall behind.
3. The replay judges nothing: it shows what real merges changed, beside the swing.

## What was measured

Run 47067378541, 3 December 2026, on commit 92eca52b9 (the script as it was there), on one runner of the build machine
(32 processors). It replayed the 14 first parents of main from 74753118e to 0cfe125c6 and measured 0cfe125c6 again 15
times, in 9.7 minutes. Before each measurement the load average of one minute was 1.4 to 14.5 (median 7.3) and 1 to 8
runner jobs were running (median 3). No measured build compiled a third-party crate.

The total of each measurement, in single-thread seconds, in the order taken (the first from nothing, then the replay,
then the repeats of 0cfe125c6):

| | Totals |
|---|---|
| Replay | 9.80, 9.87, 9.98, 9.90, 9.94, 10.03, 9.99, 15.54, 10.04, 10.07, 10.08, 10.78, 12.45, 9.96 |
| Repeats | 10.53, 10.11, 10.59, 11.32, 10.27, 10.25, 10.24, 12.76, 11.92, 10.41, 10.16, 10.14, 10.73, 10.60, 10.44 |

Over the repeats, the total's median is 10.44 s, its swing 25.4 in a hundred and its standard deviation 0.75 s. Seven
units have a median of 0.5 s or more, and all seven swing by more than 10 in a hundred:

| Unit | Median (s) | Swing | Swing of the medians of three |
|---|---|---|---|
| carry's tests in its sources | 2.16 | 24.1 | 14.7 |
| web's tests in its sources | 1.26 | 21.6 | 13.3 |
| web's test program `all` | 0.78 | 20.7 | 14.8 |
| the binary's tests in its sources | 0.62 | 48.3 | 13.6 |
| driver's tests in its sources | 0.56 | 37.9 | 12.9 |
| carry's test program `all` | 0.53 | 15.5 | 14.3 |
| driver's test program `all` | 0.52 | 40.6 | 14.1 |

The medians of three (five, from the repeats in order) swing by 16.7 in a hundred in the total, and every one of the
seven units by more than 10.

One merge's measurement took 24.1 s by the clock at the median of the replay (32.4 at most) and 78.3 processor seconds
(158.1 at most); it brought 14 units up to date at the median. The first, from nothing, took 64 s by the clock and 353
processor seconds.

The replay: of its 13 changes from one commit to the next, ten moved the total by 0.11 s or less. Three did more, and
each came back at the next commit, which changed nothing that could explain it: +5.55 at b99e503f0 and -5.49 at the
next, +0.70 and +1.68 at c624435dd and 03f1c7fac and -2.50 at the next. Those are the swing, not the merges.

By the criterion: the proposal (one build without the gate) is rejected for its swing, 25.4 in a hundred against 5,
and the median of three is rejected too, 16.7 against 5. It is not rejected for its cost: 24.1 s against 5 minutes. One
build under the gate was not measured: the machine has no gate installed.

What the numbers show, beyond the criterion (exploratory): the swing goes one way. A slower build comes with the other
jobs of the machine, and nothing made a build faster than the quiet ones: the six lowest repeats lie within 1.6 in a
hundred (10.11 to 10.27), and the quiet replays within 2.3 (9.80 to 10.03). The smallest of three repeats in order is
10.11, 10.25, 10.24, 10.14 and 10.44: within 3.2 in a hundred. The smallest of several builds was not part of the
criterion, so the next section measures it with a criterion of its own.

## A second measurement: the smallest of several builds

Written on 3 December 2026, before the second measurement. The proposal: measure each merge without the gate with k
builds in a row, and take as its reading the smallest of the k, for the total and for each unit on its own.

How it is measured: one run of the measure workflow as above, with the script as it is at the commit asked for. It
builds main's head from nothing and measures that commit 45 times in a row with
`whole_rebuild.py --lowest`, nothing changed. The readings of k are taken from the measurements in order, k after
another, with none shared; k is 1, 2, 3 and 5.

The criterion: the proposal with a given k is rejected for its swing if, over its readings, the swing of the total is
above 5 in a hundred, or more than one in ten of the units whose median is 0.5 s or more swing by more than 10 in a
hundred (the rule of the first criterion). The smallest k not rejected is taken. Where every k is rejected, the
proposal is rejected, and only one build under the gate is left. For the k taken, the largest reading of each unit over
the median of its readings is reported: it is the least that the line a reading is judged by must stand above the
median, so that a commit that changed nothing is not named.

## What the second measurement found

Run 47069475964, 3 December 2026, on commit 3b06ac67a (the script as it is now), on one runner of the build machine (32
processors). It built main's head, 558e547e8, from nothing (65 s by the clock, 354 processor seconds) and measured it
45 times in 13.6 minutes. Before each measurement the load average of one minute was 3.5 to 65.7 (median 16.4) and 1 to
8 runner jobs were running (median 3). No measured build compiled a third-party crate. One measurement, with nothing to
bring up to date, took 15.4 s by the clock and 36.7 processor seconds at the median.

The totals, in the order taken: 10.65, 10.71, 10.63, 10.77, 12.56, 15.63, 15.28, 13.81, 11.22, 11.00, 10.70, 10.68,
10.98, 10.73, 10.68, 14.14, 14.77, 11.56, 11.19, 11.09, 11.34, 10.68, 10.82, 11.13, 11.25, 15.98, 14.34, 11.40, 11.09,
13.85, 11.62, 16.11, 15.55, 15.27, 15.34, 11.87, 10.88, 10.76, 10.92, 14.42, 12.12, 13.48, 12.05, 11.76, 11.18.

| k | Readings | Swing of the total | Units of 0.5 s or more swinging by more than 10 in a hundred | Largest reading over the median, among those units |
|---|---|---|---|---|
| 1 | 45 | 48.3 | 7 of 7 | 144.7 in a hundred |
| 2 | 22 | 41.9 | 7 of 7 | 59.3 |
| 3 | 15 | 13.4 | 6 of 7 | 15.0 |
| 5 | 9 | 9.0 | 3 of 7 | 12.7 |

The 16 units of 0.1 to 0.5 s swing by up to 135 in a hundred with k = 1, 50 with k = 3 and 16.5 with k = 5.

By the criterion: every k is rejected, for the total's swing above 5 in a hundred, and k of 1 to 3 for their units too.
The smallest of several builds without the gate is rejected, and only one build under the gate is left.

What the numbers show, beyond the criterion (exploratory): the slow stretches last for several measurements in a row,
such as 16.11, 15.55, 15.27 and 15.34, about a minute by the clock, so the smallest of a few builds in a row is taken
inside the same stretch. The quiet floor of this commit is 10.63 to 10.77.

## A third measurement: one build under the gate

Written on 3 December 2026, before the third measurement, which waits for the gate to be installed on the build
machine (`docs/installing.md`). It is taken by the implementation of #635, in the measure workflow's step that times,
under the gate: main's head is built from nothing in the prepare phase, without the gate, and measured once in each of
the 15 runs of the time phase, under the gate.

The criterion: one build under the gate is rejected for its swing by the rule of the first criterion: the swing of the
total above 5 in a hundred, or more than one in ten of the units whose median is 0.5 s or more swinging by more than 10
in a hundred. Where it is rejected, no way of measuring the whole rebuild once per merge on the build machine is left
that these measurements support.

It sets nothing. The engine judges each reading of the nightly measurement as it judges a step of a fast request: by the
line of the history of the same step and unit (decisions `a-line-comes-from-the-history-of-its-kind` and
`the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit`). Where it is not rejected, the
measurement reports, for the total and for each unit of 0.5 s or more, its largest reading over its median. That says
how far above the usual readings the line drawn from the history will stand, so it says which rises the nightly
measurement can show.

## What the third measurement found

Run 47235424808, 3 December 2026, on a commit whose `measure/rust-build` ran `research/whole-rebuild-gated.py` (not
kept), on one runner of the build machine (32 processors), under the gate (`measure-gate: the machine is quiet after 0
s of waiting`). Main's commit d208ac79d was built from nothing in the prepare phase in each of the three checkouts of the
measure workflow, and measured once in each of the 15 runs of the time phase (five pairs, three sides): fifteen
readings of one commit, in three build directories. Before each reading the load average of one minute was 2.1 at the
median (5.9 at most) and 6 `Runner.Worker` processes were counted (at the median and at most). No measured build
compiled a third-party crate. One measurement took 14.8 s by the clock and 37.8 processor seconds at the median.

The totals, in the order taken: 11.27, 11.28, 11.36, 11.33, 11.30, 11.30, 11.37, 11.59, 11.30, 11.32, 11.33, 11.36,
11.33, 11.41, 11.39. Their median is 11.33 s, their swing 2.8 in a hundred and the largest over the median 2.3.

Seven units have a median of 0.5 s or more:

| Unit | Median (s) | Swing | Largest over the median |
|---|---|---|---|
| carry's tests in its sources | 2.02 | 3.7 | 2.7 |
| web's tests in its sources | 1.27 | 1.4 | 0.5 |
| web's test program `all` | 0.81 | 8.4 | 7.6 |
| the binary's tests in its sources | 0.69 | 10.2 | 8.4 |
| driver's tests in its sources | 0.62 | 1.3 | 0.7 |
| carry's test program `all` | 0.57 | 11.7 | 10.2 |
| driver's test program `all` | 0.56 | 1.8 | 0.7 |

Of the 23 other units, the largest swing is 8.7 in a hundred (the binary's test program `all`, 0.33 s) and, from 0.1 s
up, the largest over the median is 6.2 (decide's test program `all`, 0.25 s).

By the criterion: the total passes, 2.8 in a hundred against 5, where one build without the gate swung 25.4 and the
smallest of five 9.0. The units do not: two of the seven units of 0.5 s or more swing by more than 10 in a hundred (the
binary's tests in its sources, 10.2, and carry's test program `all`, 11.7), against at most one in ten, which is none
of seven. So one build under the gate is rejected by the rule as it is written, for its units.

## What was decided of the units

The third measurement failed its criterion for its units, and the criterion says that then no way of measuring the whole
rebuild once per merge on the build machine is left that these measurements support. The rule was written to keep a rise
of 2 to 5 in a hundred from being hidden by the swing. The nightly measurement does not judge a unit against a share of
its median: it judges each step and unit by the line of its own history (`a-line-comes-from-the-history-of-its-kind`), so
a unit that swings draws a line that stands higher above its usual readings than a steady one does. A swing of a unit
gives no false alarm, since the line is drawn from its readings; what is given up is the rises smaller than the unit's own
swing.

The table above bounds what those rises come to. The two units that failed the rule are the binary's tests in its sources
(0.69 s, swing 10.2 in a hundred) and carry's test program `all` (0.57 s, swing 11.7): together 1.26 s of the 11.33 s. A
rise that stays under their swing is under 0.1 s in each, which is under 1 in a hundred of the total and is not seen in
the total either, which swung 2.8 in a hundred. A rise of a unit larger than its swing is said, at the commit that made it.

The owner decided, of the units, to go on with one build under the gate and to judge each unit by its own history, for this
reason: a unit that swings draws a line of its own and gives no more false alarms. What goes unseen is a rise of those two
units smaller than about 15 in a hundred of the unit, about 0.1 s, which the total does not show either. The verdict of the
third measurement stands as written: the units failed the rule, and this decision departs from the rule. It is recorded in
`design/decisions/testing.md` among the ways of measuring, and this file is its data.

The seconds of each unit in the 15 readings were not kept: the run was made to test the criterion, and the rows its
measurement wrote were not uploaded. So it is not known from this measurement whether the swing of the two units lies on
one side of the median (slow readings, from a cause such as a cold cache) or on both. The nightly measurement's own
readings, which the engine keeps, will show it.

## A trial of the nightly script

Run 47269765406 of the measure workflow, 3 December 2026, as the measurement `rust-build` of a commit that was never kept:
a copy of the work's tree whose first parent is main's commit 001fb0496 and whose `measure/rust-build` ran the nightly
script (`ci/whole_rebuild_nightly.py`) in the candidate checkout only, the base and the twin doing nothing. In the prepare
phase, without the gate, it ran `prepare --since` main's commit 1870821a7, which chose the three commits after it by their
first parents (5ef7f04f2, 001fb0496 and the trial commit) and built 5ef7f04f2's parent from nothing; in the first run of the
time phase, under the gate (`the machine is quiet after 0 s of waiting`), it ran `measure` and `verdict`. The job took 143 s
in all.

- The three commits were measured one after the other, each by the copy of `ci/whole_rebuild.py` it holds, in 29.6, 21.9 and
  30.1 s by the clock, 82 s together. In each, the bringing of the build up to the commit took 14.7, 7.1 and 15.2 s and
  compiled 30, 47 and 45 crates and test programs, where the build from nothing of the second measurement took 65 s; the
  measured build took about 15 s each, as in the second and third measurements.
- The crates each commit changed, by `git diff --name-only`: 5ef7f04f2, 22 files in carry, driver, engine, service, store
  and work; 001fb0496, 9 files in carry, decide, driver and engine; the trial commit, 60 files in carry, driver, flow,
  service, store, web, wf-agents and work. The commit that changed `decide`, the lowest crate, compiled the most (47). This
  run did not say which units each catch-up compiled; the second trial below does.
- `measure` and `verdict` ended with 0. The JUnit file held four passed cases (the prepare and one for each commit). The
  seconds file held 183 rows, 61 for each commit; no measured build compiled a crate from outside the workspace.
- The totals were 11.51, 11.41 and 11.50 s. Their swing, 0.9 in a hundred, is of three commits that differ, so it is no
  measure of the noise, which the third measurement gave.
- The totals of the three commits and the units of 0.5 s or more are kept as the fixture of the reading of a nightly run's
  seconds (`crates/carry/tests/fixtures/whole-rebuild.seconds.csv`). The run's own file was not uploaded, since the measure
  workflow uploads only the measurement's file: the rows kept are those the script printed, and they are the rows of the
  file, not a file made to look like it.

The hour of the schedule is from the engine's records of the jobs it ran: over the 14 days to 3 December 2026 the fewest job
minutes by the hour each run was read in were 194 at 16 UTC, then 221 at 02 UTC, against 538 at the median hour; 02 UTC is
where `nightly.yml` runs, whose jobs the records do not hold.

## A second trial: what bringing the build up to a commit compiles

Run 47273476101 of the measure workflow, 3 December 2026, set up as the first trial: a copy of the work's tree whose
`measure/rust-build` ran the nightly script in the candidate checkout only. The commits were three that were never kept,
on main's commit 021a758ef, and the copy of `ci/whole_rebuild.py` in each said the units its catch-up compiled. The prepare
phase built 021a758ef from nothing; the first run of the time phase, under the gate (`the machine is quiet after 0 s of
waiting`), ran `measure` and `verdict`, and both ended with 0. The job is red because the trial's script ends with 1 to have
its log printed.

| commit | what it changed | units its catch-up compiled | the catch-up | the commit, by the clock |
| --- | --- | --- | --- | --- |
| 1 | one comment line in `crates/service/src/lib.rs`, and the tool's printing of the units | 14 | 2.6 s | 17.4 s |
| 2 | one file no crate reads | 30 | 2.6 s | 17.4 s |
| 3 | this work's tree, 62 files | 45 | 15.2 s | 30.1 s |

The totals were 11.35, 11.41 and 11.50 s, 61 rows each.

- Commit 1 compiled the library (the binary for wf-agents), the unit tests and the test program `all`, where the crate has
  one, of five crates: service, carry_base, carry, web and wf-agents. In the crates' manifests at the commit
  (`git grep` of the lines that begin with the name of a crate), service is named by carry, carry_base, web and wf-agents;
  carry_base is named by carry, and carry and web by wf-agents; no other crate names any of the five. So the catch-up
  compiled what a change of service makes stale, with the crates that use it directly or through others, and nothing else.
- Commit 3 compiled 45 units, which are all there are: 16 libraries and programs and 29 test programs. It changed `work`,
  near the bottom.
- Commit 2 changed no crate and compiled 30 units: the library of `third-party` and the 29 test programs, no other
  library. `third-party` is a dev-dependency of every crate (its manifest says so), so every test program is built from it
  and its rebuild alone makes all of them stale. What made it stale with no crate changed is not known: nothing was taken
  out to see. Whether every commit after the first pays it is not known: this is the one case. Here it cost 2.6 s by the
  clock, held under the gate. It is not in the measured seconds: the catch-up is not measured, and the tool stops where a
  second build with nothing changed compiles anything.
