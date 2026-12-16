# A check lock left after a cancelled measurement

Item #1412 checks when the engine gives back a measurement's turn. The project separately protects its shared
files. The incident below shows why ending a turn cannot establish that those files are safe to reuse.

## What the runs show

On 12 December 2026, the Whitefoot measurement `compute-regression` was cancelled during preparation. At
22:15:42 UTC, the runner logged orphan cleanup of Perl process 3770328, then Cargo and rustc. The worktree and
scratch cleanup step had already passed. The log does not identify the signal Perl received or show that all
writers had exited when cleanup began. [W960's measurement job](https://github.com/Ming-Research/Whitefoot/actions/runs/49033173899/job/150821748967)

At 22:31:04 UTC, the preparation of `firn-check-time` refused to run because the check lock still named that PID.
The check wrapper returned 75. At 22:32:05 UTC, the preparation of `firn-build` reported the same PID in the same
lock. Make reported error 75 and the measurement reported exit 1. Both logs give the same compiler build
command in a cache entry keyed by the beginning of W960's base commit. Both ran on the same machine as the
cancelled job. [W1106's measurement job](https://github.com/Ming-Research/Whitefoot/actions/runs/49034727700/job/150826758415) ·
[W527's measurement job](https://github.com/Ming-Research/Whitefoot/actions/runs/49034830563/job/150827082731)

The earlier `firn-check-time` failed an assertion in `first_excess_needs_no_suffix`. O4021 grouped that run and
W1106 by their failing step. W527 is separate evidence of the leftover lock. In the engine's records, Whitefoot's
overseer message 37 confirms that the lock was checked and moved aside. The change taking O4021 into #1412 records
that the restriction was lifted and the measurements had yet to pass a rerun. [W1095's measurement job](https://github.com/Ming-Research/Whitefoot/actions/runs/49029089180/job/150808532539)

The engine recorded the end of W960's turn as `cancelled` at 22:15:56 UTC. W1106 took the machine at 22:30:44
and W527 at 22:31:44 (`machine_holds`, machine `nuc`). The turns did not overlap. The overseer cancelled the run.
An engine timeout was not needed to produce the fault. W960 used a different runner on that machine from the
two jobs that read its lock. A lock per runner would miss that sharing.

In the records checked on 16 December, the later successful Whitefoot runs on that machine were W851's
`compute-regression` runs [49530826501](https://github.com/Ming-Research/Whitefoot/actions/runs/49530826501),
[49531843637](https://github.com/Ming-Research/Whitefoot/actions/runs/49531843637) and
[49532083779](https://github.com/Ming-Research/Whitefoot/actions/runs/49532083779)
(`timed` joined to `timed_jobs` by work and record position, after run 49034830563).
There was no later pass of `firn-check-time` or `firn-build` there in those records.

## Where the lock survives

Whitefoot's check wrapper uses a directory shared by checks of the same user. It records the owner PID and the
command. A different check refuses an existing directory. The wrapper removes its files in a Perl `END` block.
Whitefoot's workflow removes the job's checkouts and scratch directory in its cleanup step. That cleanup has no
control over the shared check lock. GitHub sends cancellation signals to a step's entry process and can end a job
forcibly. The end of the workflow run proves neither that the wrapper received a signal it could handle nor that
the wrapper ran its `END` block. [Check wrapper on the cancelled run's base](https://github.com/Ming-Research/Whitefoot/blob/5f2a0b2710d783e37e6590804ddda4b884d37fe6/.github/run-check.pl#L26-L70) ·
[Measurement workflow](https://github.com/Ming-Research/Whitefoot/blob/fe8a64f/.github/workflows/measure.yml#L142-L163) ·
[GitHub's cancellation reference](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-cancellation)

W960 printed `5f2a0b2` as its base. The checkout log also mentions an old checkout at
[`502129a`](https://github.com/Ming-Research/Whitefoot/blob/502129a/.github/run-check.pl).
Both revisions have the same wrapper blob, `31ff340ea329ae6dfd236241c631db1df561b5b7`.
An isolated replay on macOS ran that unmodified wrapper with its lock path set to a fresh
temporary directory. The wrapped command printed a readiness message and waited for input. The next invocation
returned 75 while the owner lived. After `SIGKILL` of the recorded wrapper and exit of the child, the same command
still returned 75 and printed the exited owner's PID. Removing only the replay lock made that command return 0.
In a fresh run, direct `SIGTERM` to the wrapper returned 143, removed the lock, and let the next invocation return
0. The replay uses a short fixture command to isolate the lock from compilation. The real CI jobs above show how
the same wrapper failure affects a measurement.

## What needs protection before a check starts

W960's [candidate script](https://github.com/Ming-Research/Whitefoot/blob/4f2ff9d2b62baf9aa6f10ed3de6cf33c700b69a1/measure/compute-regression#L65-L93)
asked for a compiler built from each side's commit. Its
[cache helper](https://github.com/Ming-Research/Whitefoot/blob/4f2ff9d2b62baf9aa6f10ed3de6cf33c700b69a1/.github/measure-build-cache.sh#L79-L127)
removed an incomplete entry, exported the revision there and called its
[build target](https://github.com/Ming-Research/Whitefoot/blob/5f2a0b2710d783e37e6590804ddda4b884d37fe6/compiler/Makefile#L169-L170).
Only then did the wrapper try the lock. A successful build left a completion mark.
The [current helper](https://github.com/Ming-Research/Whitefoot/blob/b865bf960995dd96f763d8bfe89b649f46aec6b2/.github/measure-build-cache.sh#L80-L141)
still removes an incomplete entry before taking the check lock. A later job for the same key could therefore
remove files while an earlier build still writes them. That is a risk from the code, not an observed deletion.
Test for refusal before cache access with a file in an incomplete entry and a child still using it.

The [workflow](https://github.com/Ming-Research/Whitefoot/blob/b865bf960995dd96f763d8bfe89b649f46aec6b2/.github/workflows/measure.yml#L117-L161)
gets its harness from the workflow revision. The
[harness](https://github.com/Ming-Research/Whitefoot/blob/b865bf960995dd96f763d8bfe89b649f46aec6b2/ci/measure.py#L189-L201)
passes the check environment to the candidate script in each checkout. Both the historical wrapper and the
[current wrapper](https://github.com/Ming-Research/Whitefoot/blob/b865bf960995dd96f763d8bfe89b649f46aec6b2/.github/run-check.pl#L27-L79)
accept a lock directory from that environment. A private directory alone would let the next run miss a
live holder. A lock taken only by the latest wrapper would miss the old build target.

On Linux, [flock](https://man7.org/linux/man-pages/man2/flock.2.html) can protect a writer that inherits the
locked file and keeps it open. The last close releases it unless a holder unlocks it first. Here the harness
starts Bash with [Python's subprocess defaults](https://docs.python.org/3/library/subprocess.html#subprocess.Popen),
which close extra descriptors. A lock descriptor held by the harness alone cannot establish that Bash and its
children have stopped. Even passing the descriptor to Bash would require every further writer to keep it.
The test for a surviving writer should include a child that closes extra descriptors.

## What blocks a second job while a writer survives

Can a second invocation enter while a child of a killed launcher can still write? In an isolated Linux CI job,
let the launcher lock a file, start a child and kill itself. The child opens a file and waits for input. Try the
lock under Python's usual descriptor handling and with the descriptor passed explicitly. Repeat the first case
inside a named systemd scope and try entering that same scope name. Release the child and check its write.
Reject an entry rule if it admits the second
invocation before that write or still refuses after the last writer exits. An unavailable user manager fails
the scope trial there. A hosted job cannot establish what the measurement machine provides.

On 16 December 2026 the [Linux job](https://github.com/Ming-Research/wf-agents/actions/runs/49780113209/job/153360864736)
ran the [three cases](https://github.com/Ming-Research/wf-agents/blob/24729794e54ecd1196895239970a1a5d90bae32c/.github/workflows/measurement-writer.yml)
on Ubuntu 24.04. In each case the launcher exited with status -9. The child wrote only after the second
attempt, and the job checked the contents after the child exited.

| Entry rule | While the child could still write | After it exited |
| --- | --- | --- |
| File lock, Python defaults | Admitted | Admitted |
| File lock, explicit `pass_fds` | Refused | Admitted |
| Same name for a user scope, Python defaults | Refused as already loaded | Admitted |

The file lock in the scope case also admitted the contender. The scope remained occupied independently of
the descriptor. A [scope](https://man7.org/linux/man-pages/man5/systemd.scope.5.html) lasts while it has
processes. Children inherit [cgroup membership](https://docs.kernel.org/admin-guide/cgroup-v2.html) at
creation and processes can move. Before relying on this result, check that both runners reach the same
user manager and that all writers stay in the scope, including those started by the build tools. The trial
used one child and one user manager. It did not test a runner service, lock recovery or GitHub cancellation.

## What an automatic recovery would have to prove

The old directory has a PID and a command. Neither identifies all writers or ties the directory to one
workflow attempt. A missing PID, a command in a cache directory, the age of the lock and a completed GitHub
run cannot supply that evidence. Keep an existing unmarked lock for inspection. Forwarding a signal helps
on an orderly exit but cannot run cleanup after a forced stop.

One candidate is for the workflow to take the same named scope before each use of shared files, including
cleanup. It would reserve the existing host lock with a complete record of the run, attempt, job and scope
before allowing any writer to start. The check wrappers would use their existing directory setting inside
that reservation. Only a later successful entry into the same scope could retire a matching reservation.
If cleanup runs before the runner ends the children, it must leave the reservation in place. A later job
can check it again before touching the cache. Test loss of the launcher, loss of cleanup, a second claimant,
an unrelated lock, a changed record and an unreadable one. A failure to identify the owner must preserve the
lock and explain the refusal. No part of this proposal has run on the measurement machine.

## When the engine gives back the turn

In `crates/carry/src/host/github/fast.rs`, `run_measurement` gives each slice the time left after earlier
slices. For a running slice that exceeds this limit, `execute` asks GitHub to cancel once in that wait.
The host maps HTTP 202 to acceptance and 409 to conflict (`gh.rs` and `api.rs`). Either reply leaves the
engine following the run. A failure to read the run can end the wait with an error.

On a completed run the engine reads the actual outcome. It distinguishes a cancellation after the timeout
request from an outside cancellation. If GitHub still reports the run open when the engine checks after
another interval equal to the slice's limit, the engine reports `Unended` and ends the turn. The interval
counts from the cancellation request. The unfinished slice contributes no rows to the comparison. Results
from earlier completed slices remain available.

The local turn and the end record are separate. In `run_slice`, `Holding` owns the turn through `execute`.
Dropping the turn removes its active claim in `machines.rs`. While a claim exists, `turn_asked` cannot
authorize a competing measurement. Before a fresh turn on an engine-only machine, `drain` checks runs,
placements and busy runners even if an earlier local turn has ended. These checks do not identify users
of a project's files.

The [engine test](https://github.com/Ming-Research/wf-agents/actions/runs/49778076961/job/153353833510)
checks that the cancellation reply alone ends neither the request nor the record of the turn.
[CI on `bb0028e`](https://github.com/Ming-Research/wf-agents/actions/runs/49780969096/job/153363863360)
passed that test, the case where cancellation never takes effect and the check for an empty machine.
The first test at that revision reads only completed turn records at the reply. Checking `Machines::held`
there and after the wait would also catch an early release that left the record open.

## What remains for the project

A runner test in the project must also prove that a later prepare can proceed, including after a forced stop, and
that it preserves locks still in use or whose owners cannot be established.

The real workflow takes the check command from the revision being measured. A fix made only in the latest check
wrapper can leave a historical base using the old lock. The project-side verification needs an actual workflow
pair on the same runner machine with an older base, the current check and a live or unidentifiable holder. This is
an operational verification of cancellation and admission, with no performance measurements needed.
