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

## The two windows of the readers

The test reads the script's files while a start of another line, the review round, may still be writing them: the loop
starts it when the build ends, beside the fork the test then asks for. Reading the starts had two windows the change
above does not close:

1. `starts()` counts numbers while `n.args` exists, one after another. A start that has taken a number below the
   fork's and not yet written its `n.args` makes the count stop before the fork ("one fork ran").
2. `Given::of` reads `n.env` with `expect`. A start that has written `n.args` and not yet created `n.env` makes it
   panic ("the environment is kept").

Neither was seen in the 3,600 runs above, so neither was changed then. The second was seen on 2026-12-23: the fork test
failed with "the environment is kept: NotFound" in `all-rust-tests` (run 51343591137) and passed on a rerun of the same
commit (run 51344959545).

## Seen again with a pause in the review's start (2026-12-23, fast workflow, the fork test alone)

A pause in every start does not show either window: two commits with a 3 s pause in every start, one after the number
is taken (863ba53a001a, runs 51349325307 and 51349331448) and one between `n.args` and `n.env` (4e6f17e9066c, runs
51349336147 and 51349342018), passed all four runs, because the fork is held back as long as the review is. The pause
has to fall on the review's start alone: here, on a start whose arguments name none of `--fork`, `--resume` and
`--refuse-tools` (the plan's and the review's; the test waits for the plan's).

| probe | pause | result |
|---|---|---|
| 49137ca60d03 | 3 s between `n.args` and `n.env` | failed: "the environment is kept: NotFound", at start 4, not the fork's (run 51350110238) |
| 3b074fe5df41 | 3 s between the number and `n.args`, the fork taking its number 1 s late | failed: "one fork ran" (run 51350617046) |
| c112b7da3258 | both, with the change below | passed (run 51350621818) |
| 2fcdc5a55a16 | none, with the change below | the ten tests of `real::program` that run the script passed (run 51350626801) |
| 2a8a551d6829, the pre-change script | 3 s between `n.args` and `n.env`, on the review's start | failed: "the environment is kept: NotFound" (run 51352195974) |
| 6579bce565a9, the pre-change script | fork 1 s late, and 3 s between the number and `n.args`, on the review's start | failed: "one fork ran" (run 51353160835) |
| c3688807bdd7, the change | both pauses | passed (run 51352191161) |

The probes of the last three rows are commits of this work that are on no branch. The run numbers of the first two rows
were recorded by the probe's author; both are in the fast workflow's records, and their results were not read again.

## The change

The script makes `n.whole` last, after it has read the start's standard input, so a start is whole once that file is
there. The readers count only the starts that have `n.whole`, in the order of their numbers. A start that has taken its
number and not yet made the file is passed over, and the readers do not wait for it. A reader that fails names the
starts that have a number and no `n.whole`. What the test asks about (the plan's, the build's, the fork's and the
ping's starts) has ended or printed its return by then, so the fork test does not wait for the review.

The exact checks of the fork test (exactly one fork, exactly one ping, exactly one build, none refused) count only the
starts that are whole. A start still in flight at the read is not counted by them. The refused-fork checks rest on the
engine's refusal, which returns before any program starts (`ForkFailed::before_start`, crates/carry/src/agents.rs). Should
a refused fork's program start anyway, a start still in flight at the read is counted by the later exactly-one-fork
check once its record is whole. Only a start whose standard input stays open is missed by all checks, because its record
is then never whole: `push()` in crates/carry/src/process.rs closes the pipe unless it is kept open, and the script
reads its input to the end before it writes `n.whole`.

The test `a_start_still_being_written_is_not_counted_and_hides_none_after_it` holds a start's standard input open, so
its record is not whole, and runs a second start to its end. With the counting of the arguments files it fails: the
first start is counted, `[1, 2]` against `[2]` (run 51352185705). With the change it passes, in 0.018 s and 0.027 s
(run 51352202499).

The change passed the fork test with both pauses (run 51352191161), and the fast workflow's checks on the change without
pauses: the new test and the fork test, lint, rust-workspace-lint and all-rust-tests (run 51352202499).

The messages of two other failures of this test (runs 51278647236 and 51327800965) were not read: the records keep the
runs, not their messages. Observation 1717 records another failure, in a group run (run 46569711727), where the fork it
found had the review's standard input.

The rate of the failure after the change was not measured. At one in 150 to 300 runs, a loop would need about a
thousand runs of the test body; the change is judged by the two pauses above.

## Not tried

The same claims on macOS, where the owner's machine runs the test: the failure was seen only in CI.
