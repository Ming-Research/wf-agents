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

The build machine has no measurement gate installed: a first run on 3 December (run 47065293937) did its prepare phase
and failed at the step that times, which needs the gate, and kept none of its numbers. So everything is measured in the
prepare phase, without the gate, and the script prints a summary and ends with 1: the workflow keeps only what a
failed step printed, and the engine gives its last 4,000 bytes. The repeats under the gate are not made.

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

Not measured yet.
