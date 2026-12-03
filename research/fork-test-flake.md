# The fork test's occasional failure: the stand-in script's numbers were not exclusive

The test `real::program::a_lines_next_round_its_fork_and_its_ping_go_on_in_the_session_the_program_named` failed about
once in 150 to 300 runs (1 in 300 and 2 in 340, measured while checking #634), always at the check that the fork's
message ends with the fork's question: the start it found held the review round's message. Measured on 2026-12-02
in the project's CI (the fast workflow, a work's own checkout), on main at the commit before work W638.

## Question

Does the engine give the review's words to the fork, or does the test read the wrong start?

## What decided it

The test body was run 400 to 500 times in a row in one test, with the script of the stand-in agent writing a trace.
Three runs of 500 rounds, in parallel: two failed, after 5 and 31 seconds of a round of about 0.2 seconds; one passed
in 89 seconds. Each failure printed the same:

- start 3 had the arguments of the fork (`--fork`, `--resume stand-in-1`) and the standard input of the review round;
- the trace held two lines `claim 3`, from two processes (the fork's, with 87 arguments, and the review's, with 51),
  and then `stdin-done 3` twice: both processes took the number 3 and wrote the same files.

So the engine gave each start its own message. The script that stands in for the agent gave one number to two starts
that began at once. The script takes a number by the first `mkdir "$log/$n.start"` that succeeds, which is exclusive
where `mkdir` is.

A small test of the primitives, four shells claiming one name at once, 300 times each, on the same CI machine
(`/tmp` is tmpfs; `mkdir` is the Rust coreutils' 7.0.0, `/usr/bin/mkdir -> ../lib/cargo/bin/coreutils/mkdir`):

| claim | rounds, of 300, without exactly one winner |
|---|---|
| `mkdir` | 15 |
| exclusive create with `set -C` | 0 |
| hard link `ln` | 0 |
| `mv -n` | 0 |

A run of four shells taking numbers by the script's own loop gave all four the number 1 in its first round.

## After the fix

The script takes a number by `( set -C; : > "$log/$n.start" )`, which fails where the file is there. The test
`starts_that_run_at_once_each_take_a_number_of_their_own` (eight starts let go together, a hundred rounds; first
measured with two hundred rounds, 1.4 s; with a hundred, 0.71 s) failed in its first round on the old script (8 starts
took 6 numbers) and passed on the new one. The fork test's body, run 3,600 times (six tests of 600 rounds, at once),
passed every time; the same body run in three tests at once, before the fix, failed in two of the three within 31
seconds.

## Two windows of the readers, not seen

The test reads the script's files while the review round, a start of another line, may still be starting. Reading the
starts has two windows the fix does not close:

1. `starts()` counts numbers while `n.args` exists, one after another. A start that has taken a number below the
   fork's and not yet written its `n.args` makes the count stop before the fork, and `starts_with("--fork")` then
   finds no fork (the test panics with "one fork ran").
2. `Given::of` reads `n.env` with `expect`. A start that has written `n.args` and not yet created `n.env` makes it
   panic.

Neither was seen in 3,600 runs after the fix (six tests of 600 rounds at once), so neither is fixed: a defect not seen
is not fixed. If a later failure of this test or of another that reads the starts says "one fork ran", or "the
environment is kept", it is one of these. To confirm, run the test body in a loop on CI as the 3,600 runs were, and on
failure print `starts()`, and for each number which of `n.start`, `n.args`, `n.env` and `n.stdin` exist; a number with
`n.start` and no `n.args` is the first window, one with `n.args` and no `n.env` the second. The fix then is to make
a start's files appear whole before any reader counts it, or to read only the starts that have ended.

## Not tried

The same claims on macOS, where the owner's machine runs the test: the failure was seen only in CI.
