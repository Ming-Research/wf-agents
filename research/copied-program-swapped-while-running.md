# How a copy of a system program ends when the install's test swaps it, measured on 2026-12-06

Whom it serves: the test `installing::tests::a_program_that_is_running_is_replaced_and_goes_on_running` in
`crates/wf-agents/src/installing/tests.rs`, and whoever next changes the program that test runs or sees it fail again
(#725). It is kept while that test runs a copy of a system program as the program it replaces.

## The question

On 2026-12-06 the nightly workflow failed on main (commit 4345df493, GitHub run 47638013894, runner 14900k-2) with this
test alone: the copy of `/bin/sleep` said `coreutils: unknown program 'wf-agents'` and ended, and the test said "the
running program was ended by the swap". #671 had already made the test start the copy with `sleep` as its argv[0]. Why
does the copy not run as `sleep`, and why did the test pass in most runs?

The probes below were exploratory: no criterion was written down before they ran.

## How it was measured

A test added to #725's branch for the purpose, and taken out once run, ran in the fast workflow (the engine's
`run_tests`) on runner 14900k-6, GitHub runs 47640665026 and 47640989167. Each case copies the program into a new
temporary directory, starts it from the test, and times it with `Instant` from the moment the start returned.

## What was found

1. The machine's `/bin/sleep` is `/usr/bin/sleep`, a symbolic link to `../lib/cargo/bin/coreutils/sleep`; it says
   `sleep (uutils coreutils) 0.10.0`, is 11,807,104 bytes and names the glibc loader `ld-linux-x86-64.so.2`. It is one
   program for every utility, which picks the utility by its own name.
2. Where it takes that name, from the source: uutils from 0.8.0 (released 2026-04-06), built for glibc on Linux, takes
   the path the kernel ran (`AT_EXECFN`), and takes argv[0] only where its last part is the same
   (`src/common/validation.rs`, `binary_path`, the same in tags 0.8.0 to 0.13.0); 0.7.0 and before took argv[0].
   Ubuntu's package adds `require-utility-to-be-invoked-at-matching-path.patch`, which at the start compares that name
   with the last part of `readlink /proc/self/exe` and exits with 1 where they differ.
3. Started 20 times each with no swap, each waited for at most 300 ms:

   | The copy's file | Started by | How it ended |
   | --- | --- | --- |
   | `wf-agents` | its path (the test before #671) | by itself after 0.94 to 1.54 ms, code 1, `coreutils: unknown program 'wf-agents'`, 20 of 20 |
   | `wf-agents` | its path, argv[0] `sleep` (the test on main) | by itself after 1.18 to 1.47 ms, code 1, the same words, 20 of 20 |
   | `wf-agents` | a symbolic link `sleep` to it | by itself after 1.02 to 1.48 ms, code 1, ``Security violation: Requested utility `sleep` does not match executable name``, 20 of 20 |
   | `sleep` | its path | still running at 300 ms, then ended by the test's SIGKILL |

   So argv[0] changes nothing on this machine: the test on main runs a program that ends by itself about 1.2 ms after
   it starts, on any runner.
4. The test as on main, 20 times: the swap was done 22 to 65 µs after the start returned and the look at the program 23
   to 66 µs after it; the program was alive at every look and ended by the test's SIGKILL, so the test passed each
   time. It passes whenever the look comes before the copy reaches its own end, and fails where the test's thread is
   held about a millisecond between the start and the look. Guess, not measured: the nightly run, which runs the whole
   suite at once, holds it so on some nights. The engine's records of checks hold one other failure of this test, in
   W664's check of commit 147394c6, before #671.
5. The copy named `sleep`, swapped at once: 5 of 5 ended by themselves with code 1, saying ``Security violation:
   Requested utility `sleep` does not match executable name: /tmp/…/sleep (deleted)``; just after the swap
   `/proc/<pid>/exe` read `…/sleep (deleted)`. Swapped once it had run 50 ms: 3 of 3 were alive 200 ms later and ended
   by SIGKILL. So a copy named for its utility still ends by itself where the swap comes in its first millisecond or
   so, before Ubuntu's check has run.
6. A copy of `/bin/bash` (`GNU bash, version 5.3.9(1)-release`, 1,540,520 bytes) named `wf-agents`, started with `-c
   'echo running; read -r line; exit 0'`, swapped once the test had read `running`, then sent a line: 20 of 20 said
   `running` after 0.69 to 1.12 ms, were swapped, read `…/wf-agents (deleted)` at `/proc/<pid>/exe` (they ran on from
   the file that was replaced) and ended with code 0, 0.83 to 1.43 ms after the start. Copying `/bin/bash` took 0.15 to
   0.25 ms, against 1.39 to 2.77 ms for `/bin/sleep`.
7. The runner is a systemd service (cgroup `system.slice/actions.runner.Ming-Research.14900k-6.service`), with
   `NoNewPrivs` 1, no seccomp, CPUs 0-31 and nice 0. No runner started by hand was left to compare with, so whether the
   systemd start changes how often the test's thread is held was not measured.

## What was concluded

- The copy of `sleep` never runs as `sleep` on this machine, with or without argv[0] `sleep`; the test passed only by
  looking before the copy ended. The fault is the test's: it swaps a program that has not finished starting.
- A stand-in that says when it has started, and ends by itself on a sign from the test, takes the timing out: the test
  waits for that event before the swap and judges the program by how it ended. Of the programs tried, a copy of bash
  does so (item 6). This was measured on one machine, Ubuntu with uutils 0.10.0, on one day.
