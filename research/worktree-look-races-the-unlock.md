# The look at a worktree's marker races its unlock

Question: four tests (the start, the place, the start of a reopened work, and the fork's stand-in) look at the worktrees
list while the worktree's files are written without the repository lock. In their CI failures the worktree is already
registered and written, and its `locked initializing` line is gone. Does a join that polls the look in the same step
the lock is released reproduce that failure when the unlock is ahead of the look, and does a join that polls the look
in a fixed order keep the marker in every round?

## What the records show (read on 2026-12-23)

- The owner's pasted CI listings, in the answer to r1_questions failing-run-output: run 51384063582 at acts.rs:3443,
  and run 51401681263 at acts.rs:3461. In both the worktree is listed with HEAD set and no `locked` line.
- The timing records (`timed_tests`, joined to `tests_ever_reported` by name) hold these readings not passed, with the
  deliberate red runs left out. A deliberate red run is a temporary commit run to check that a test goes red; its commit
  title says so: 4758e0ff3c, 9da7e88b9c and 07e62b5527.
  - start test: 1 in 259 readings (work 1857 at 456).
  - place test: 1 in 257 readings (work 1857 at 832).
  - ends test: 0 in 253 readings.
  - fork test: 0 in 239 readings.
- The two non-deliberate failures are on the branch of work 1857, at commits a6b66e8cd5 and 1525ffeb66.

## The chain under test (inferred; the run A results below are consistent with it)

`tokio::join!` polls its branches in a rotating order: the first poll starts with the first branch, and the starting
branch moves on by one on every poll of the join (tokio 1.54.1, macros/join.rs). The start future drops the repository
lock and then runs `fill`, which resets the files and then runs `worktree unlock`. The look takes the lock and lists.

The marker goes missing only in this order: the poll that drops the lock is one where the look is polled first and is
pending on the lock; the next poll starts with the start future, which sees its reset finished and spawns the unlock;
then the look runs its list while the unlock child is still running. The reset must finish during a pause of the
runtime thread, so the pause matters. Whether the drop poll is one where the look is first depends on how many polls
the start takes before it. Under the probe's pause that count is taken to be fixed per test (inferred), so one of the
two variants below should show the failure, and the other should not. Without the pause it can differ: the place test
failed in CI, and variant N of it never lost the marker.

## What is compared

Run A: the join as the tests have it (default order), with two variants per test, 20 rounds each.
Run B: the same two variants, with the look polled after the start in every poll (`biased`, start first). This is the
shape the fix would take.

The variants wrap the start, or fork, future. Variant N: after each Pending of that future, the thread sleeps 100 ms,
and the wrapper returns Pending. Variant E: as N, and after the first Pending the next poll returns Pending without
polling the future. That extra poll changes the parity of the poll that drops the lock. Nothing else in the code changes.

## Rejection criteria

Run A, per test: (i) marker-missing rounds in exactly one variant: the chain explains that test under this condition.
(ii) marker-missing rounds in both variants: the chain is rejected for that test, and another cause is possible.
(iii) none in either variant over 20 rounds: the chain is rejected for that test, and the stall does not reproduce the
failure.

Run B: any marker-missing round in either variant rejects the fix shape.

A run that shows the chain (case i in at least one test, and run B clean) leads to a change to the tests. Otherwise the
tests stay as they are, and this note records the result.

## Approaches considered and not taken

- `futures_util::future::join`: it is exported without a Cargo feature (futures-util 0.3.34, src/future/mod.rs), and it
  polls its first future and then its second on every poll (src/future/join.rs). It gives the same fixed order as
  tokio's `biased`. Not taken: tokio documents the biased order, and the tests already use tokio's `join!`.
- A hand-written join that forces the order: the poll that drops the lock is not known without changing the code under
  test, and a forced order decides the outcome before the test runs.
- Checking only that the directory exists: this drops the detection of writes made while the lock is held.
- Running the look in `tokio::task::unconstrained`, outside the cooperative budget: it guards a path that was not seen
  (the known exception under "Why the fix holds").

## Results

### Probe runs

Each cell is the number of rounds, out of 20, in which the marker was missing. The fork has 5 functions of 4 rounds each,
so its cells add up to 20.

| Test                 | Variant | Run A, default join | Run B, start first |
|----------------------|---------|---------------------|--------------------|
| start                | normal  | 20                  | 0                  |
| start                | extra   | 0                   | 0                  |
| place                | normal  | 0                   | 0                  |
| place                | extra   | 20                  | 0                  |
| reopened start       | normal  | 0                   | 0                  |
| reopened start       | extra   | 20                  | 0                  |
| fork                 | normal  | 20                  | 0                  |
| fork                 | extra   | 0                   | 0                  |

- Run A, start, place and reopened start: commit ceb10ac57135, CI run 51421243112.
- Run A, fork: commit adc68ec3dc43, CI run 51421951256 (the fork's 20 rounds do not fit the 27 s limit of one test, so
  they ran in five functions).
- Run B, start, place and reopened start: commit b6868836b9, CI run 51421237369.
- Run B, fork: commit fa884f36b5, CI run 51421948646.

The probe commits are not on HEAD or on any ref. They are descendants of 58efa7cc99, and git may delete them. The numbers
above and in the reruns below are the record.

### Reruns of the same commits

The counts below come from reruns of the same commits. Each cell is the same measure as in the table: rounds out of 20
with a missing marker.

| Test                 | Variant | Run A rerun | Run B rerun |
|----------------------|---------|-------------|-------------|
| start                | normal  | 20          | 0           |
| start                | extra   | 0           | 0           |
| place                | normal  | 0           | 0           |
| place                | extra   | 20          | 0           |
| reopened start       | normal  | 0           | 0           |
| reopened start       | extra   | 20          | 0           |
| fork                 | normal  | 20          | 0           |
| fork                 | extra   | 1           | 0           |

- Run A rerun, start, place and reopened start: commit ceb10ac57135, CI run 51441321402. Fork: commit adc68ec3dc43,
  CI run 51441311683.
- Run B rerun, start, place and reopened start: commit b6868836b9, CI run 51441316369. Fork: commit fa884f36b5, CI run
  51441326498.
- Each probe test fails with its RESULT line as the panic message, so the count is in the failure output. The panic
  lines are crates/carry/src/acts/tests/probe.rs lines 92, 114 and 151 in commit ceb10ac57135, and
  crates/carry/src/agents.rs line 8770 in commit adc68ec3dc43. A "0 of 20" is therefore a count. In each rerun every
  probe test fails, as expected. All 32 probe tests in the reruns printed their count.

The RESULT lines, as the test output gives them:

```
run 51441321402, commit ceb10ac57135 (run A rerun)
RESULT probe_start_normal: marker missing in 20 of 20 rounds
RESULT probe_start_extra: marker missing in 0 of 20 rounds
RESULT probe_place_normal: marker missing in 0 of 20 rounds
RESULT probe_place_extra: marker missing in 20 of 20 rounds
RESULT probe_ends_normal: marker missing in 0 of 20 rounds
RESULT probe_ends_extra: marker missing in 20 of 20 rounds

run 51441316369, commit b6868836b9 (run B rerun)
RESULT probe_start_normal: marker missing in 0 of 20 rounds
RESULT probe_start_extra: marker missing in 0 of 20 rounds
RESULT probe_place_normal: marker missing in 0 of 20 rounds
RESULT probe_place_extra: marker missing in 0 of 20 rounds
RESULT probe_ends_normal: marker missing in 0 of 20 rounds
RESULT probe_ends_extra: marker missing in 0 of 20 rounds

run 51441311683, commit adc68ec3dc43 (run A rerun, fork)
RESULT probe_fork_normal_1: marker missing in 4 of 4 rounds
RESULT probe_fork_normal_2: marker missing in 4 of 4 rounds
RESULT probe_fork_normal_3: marker missing in 4 of 4 rounds
RESULT probe_fork_normal_4: marker missing in 4 of 4 rounds
RESULT probe_fork_normal_5: marker missing in 4 of 4 rounds
RESULT probe_fork_extra_1: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_2: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_3: marker missing in 1 of 4 rounds
RESULT probe_fork_extra_4: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_5: marker missing in 0 of 4 rounds

run 51441326498, commit fa884f36b5 (run B rerun, fork)
RESULT probe_fork_normal_1: marker missing in 0 of 4 rounds
RESULT probe_fork_normal_2: marker missing in 0 of 4 rounds
RESULT probe_fork_normal_3: marker missing in 0 of 4 rounds
RESULT probe_fork_normal_4: marker missing in 0 of 4 rounds
RESULT probe_fork_normal_5: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_1: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_2: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_3: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_4: marker missing in 0 of 4 rounds
RESULT probe_fork_extra_5: marker missing in 0 of 4 rounds
```

### Exploratory run, not in the table

Commit 3b062307dd, CI run 51416149472 (the run concluded success): the two `probe_loop_` tests in `acts.rs`,
`probe_loop_a_start_look` and `probe_loop_a_place_look`. Each runs the look for 400 rounds under the default join, with
no stall, and asserts the marker in every round. Both passed, so no round lost the marker. Their output is not kept.
Inferred: the stall is what makes the loss show in this probe.

### Conclusion by the criteria

Run A, original: each of the four tests has marker-missing rounds in exactly one variant, in every round (start in
normal, place and reopened start in extra, fork in normal). That is case (i) for each test.

Run A, rerun: start, place and reopened start are case (i) again. The fork is not: its extra variant has one
marker-missing round (`probe_fork_extra_3`), so the fork has marker-missing rounds in both variants, which is criterion
(ii). By the criteria the chain is rejected for the fork test, and another cause is possible. That one round is not
explained.

The fork's change stays with the other three tests. The fork's stand-in also releases the repository before it writes
the files (`drop(held)` before `fill` in `stand_in`, git.rs:704-705), the same shape as start and place. The counts show
that the change removes the missing marker in the probe's fork: no fork variant has a missing round in either run of
run B, while the fork's normal variant is missing in 20 of 20 rounds in both runs of run A. They do not show that the
chain is the cause. The change stays because the code has the same shape at the fork.

Run B, original and rerun: no round in any test or variant shows a missing marker. The fix shape goes ahead.

### What the probe does not show

It does not show that the two CI failures had this cause. The probe puts a 100 ms stall at a fixed point, so it shows
that this order can lose the marker, not how often CI hits it. In the timing records the failures are 1 in 259
readings for the start and 1 in 257 for the place; none for the reopened start or the fork. The fork's extra variant
gave one missing round in one of the two runs of run A, so the fork's counts are not the same across those runs.

The probe code is not on HEAD or on any ref, as stated above. Its wrapper is the one described under "What is compared",
built with `std::future::poll_fn`. Each probe test fails with a RESULT line as its panic message, giving the number of
rounds with a missing marker.

### What the code adds about the two CI failures (inferred from the code and the two listings)

Both listings show the worktree registered and its `locked` line gone, so `worktree unlock` had already removed it. The
only unlock is in `fill`, after the reset, in the same future that lets the repository go, and the look does not yield
between taking the repository and the end of its list. So the start was polled again after it let the repository go and
before the look listed: the look did not take the repository in that poll. With the default order, the order under "The
chain under test" is the one way the code allows this. It also needs the reset to have ended between those two polls,
and the unlock to have run ahead of the list; no CI run observed either.

### The fix and its checks

- The fix is commit 141750fa0b. The four tests, and the checks lint, rust-workspace-lint, all-rust-tests and oldest-git,
  passed in CI run 51423232894.
  The same form of the tests, on the branch with main merged in, is commit f84b21fad1: the four tests and the same
  checks passed in CI run 51445500028.
- The reverse check is commit fad14cebd978, off the branch: 141750fa0b with the repository let go only after the
  worktree's files are written. In CI run 51423226387 each of the four tests fails.

### Why the fix holds (inferred from the code; run B agrees in both variants)

With `biased`, the start is polled first in every poll, so the look takes the repository in the poll where the start
lets it go, and lists before the start is polled again. Only a later poll of the start can begin the unlock, so the
marker is still set at the look, however long git or the machine takes. The fix does not depend on which poll the lock
is let go in.

There is one known exception, which is not fixed here. The look's `lock()` takes part in tokio's cooperative budget (128
operations per task poll, tokio 1.54.1, the version in Cargo.lock). If the task had used the budget up in the poll where
the start lets the repository go, the look would move to a later poll and could miss the marker. This is inferred from
tokio's source; no test, probe or log has seen it.
