# Direct checks and batches

How an agent's small checks are answered in seconds by a machine the engine reaches over ssh, and how finished works
are merged many at a time by an item that mends what they break together. The engine runs direct, reach and whole checks.

## Why

Measured on 73 proof works of 1,500 to 5,000 lines merged from 25 to 30 December 2026: a work took 16.6 hours at the
median from its start to its merge (20 at the mean), of which its agents worked under 2. It asked for 29 checks at the
median, each answered after about 13 minutes at the mean, though the job itself took about 3.5. Merging took 6.2 hours
at the mean. One work of the same size done by hand on the build machine took 2.3 hours: it built 89 times, half of the
builds in 7 seconds or less, and merged in about 10 minutes.

So the time goes into waiting, and into merging again after other works merged first.

## The three checks

| Check | When | What it runs | What it finds | Who mends |
|---|---|---|---|---|
| Direct | while writing, as the engineer asks | the files changed and the tests named | faults where the work is being written | the engineer |
| Reach | the engine, before the first review and again if needed before lots or `mq` | all that the change reaches | what the work broke elsewhere | the engineer |
| Whole | the engine, on a batch | every check a merge needs | what the works break together | the batch's mender |

## Part 1. Direct checks and the reach check

### What the engine does today

`run_tests` sends a request for named tests and checks directly when the installation gives an ssh name and a
slot count for the project, and main declares the executable. Projects sharing an ssh name share the slots.
Only one call per work can ask for a machine slot at a time. The machine takes waiting calls in arrival order.
The engine applies a new slot count and wakes waiters only when it accepts the settings. It records both waits
apart from the run. A measurement, a workflow named by hand or a request for a job log keeps the whole call
hosted. Lots stay hosted. A batch can send named full workflows to the same command.

[Direct checks](fast-checks.md#direct-checks) gives the settings and the command's input and output. The engine
sends a small supervisor in the same ssh command. The project's installed program sets up the sandbox and the work
directory. It builds what changed since the last passing check or the base, the names asked for and what they need.
The engine keeps the destinations used by each work in its data directory. At the end it asks every one to
remove the directory, even if disabled since. It releases the repository lock first and allows a minute in all.
It clears the work's saved calls even if the machine was down and every call went hosted.

### The machine

1. The installation names the machine, not a project: its ssh name, the requests it answers at once, and which projects
   use it. Its processors are one pool, so its limits are one too.
2. The project's declaration names the command that answers a request. The command is main's; what it builds is the
   commit's, as with the hosted workflow.
3. The engine counts `run`, `reach` and `whole` separately per ssh alias. The installation sets `slots` for
   direct calls and `reach_slots` for reach (two by default). One whole check may run at a time. For Whitefoot
   the proposed limits are 12, 2 and 1. The installed command sets memory limits and processor weights
   (for example, `CPUWeight` of 100, 20 and 10).
4. The installed command must give a request a sandbox (`bwrap`) with no network, no home directory, the toolchain and main's build read-only, and
   its own work's directory. Proofs and tests are programs an agent wrote (principle agent-writing-is-data), and one
   that could write another work's directory, main's build or a batch's could turn a red check green. Only `whole` may write the batch build. Only `main` may promote it.

### The live hour

The engine keeps one SSH channel per distinct `github.direct.ssh` name. It uses the checks' client and
control socket. Starting Python once lets it keep the previous counters without starting a program at
each reading. It reads Linux counters every two seconds. A lost channel retries after one second,
then twice as long each time up to a minute. This never changes where checks run.

System shows the last hour above By time. CPU counts busy time across all threads. Memory in use
excludes available memory. A tick marks a rise in full memory pressure. Disk wait measures full I/O
pressure over the interval. The rates count sectors read and written on the device holding home.
Each machine keeps up to 1,800 readings in memory. A missed reading breaks the lines. A restart starts
them afresh. The page takes the hour and then changes over one event stream while Live is visible.

The direct job gives the work, machine, request time, wait and run. The job names `direct`, `reach`
and `whole` give the kind. The engine reads recent answers again at startup. Live plots fast checks
at request time and includes the wait in the height. The history below it measures run time alone.
The dispatch file says which workflow took over but has no timing. Live keeps the time to hand over
in memory until the hour ends or the engine restarts. Those requests count only under Sent to GitHub.

Reach and whole bars begin after the wait. A whole check links to the batch's work. Warm builds
come from populated `wf-direct-warm-*` scopes or services in the cgroup v2 tree. The bar covers
the readings that saw a warm build. The tree gives no wait or reliable work number. Without a
readable tree the row is absent.

### A request

1. The engine pushes the commit to a bare repository on the machine and starts the command there, over one connection
   kept open: 0.05 seconds a call where a new connection takes 0.5.
2. The installation, work, tool call and commit identify a direct request. Before pushing, the engine saves
   the commit and destination. The supervisor takes the work lock and checks that the input pipe is still open.
   It advances the installation's counter for this work in the bare repository before starting the command.
   It holds the lock until the command and its children are gone, so an older attempt cannot write after a
   newer one. Removal advances the same counter and leaves it in place. The engine keeps no copy. A restart
   can retry an unfinished call even if another ran first. It gets a fresh number and keeps its call ID.
   Closing the input pipe stops the command and its children. The command must keep and replay a finished
   call's result if the engine stopped before recording it. The engine saves the whole answer, including the
   lock step and any warning about untracked files, before publishing the reading. Once that reading is recorded
   it returns the saved answer before checking the branch against main.
3. The command writes one JUnit document in the form of the hosted workflow (`crates/carry/src/host/github/results.rs`),
   so the engine reads both alike.
4. A direct request stops at 5 minutes or the fast workflow's limit if shorter. The command must report the file
   it was building before that stop if it can. A hard stop gives the time limit alone. Of 417 builds of proofs,
   half took 6 seconds or less, 72% took 10 or less and 90% took 38 or less. A command that can tell beforehand
   that a request is too large for the machine, or cannot finish it in time, hands it over (exit status 75), and the
   engine sends it to the hosted workflow.
5. The result says how many files above the change were not built.

### Directories

1. Each work has a directory, begun as a copy of main's build that shares its blocks, and removed when the work ends.
   One is about 8 GB as counted, of which only what the work changes takes new room.
2. A build sees its directory at the same path whichever work it is; the caches of rustc are void at another path
   (`docs/fast-checks.md`, principle 2). The sandbox gives it that path.
3. The installed command can promote the last passing build of a landed batch by one rename.
4. A build is taken as main's only from the batch's own directory, which no program of a work can write while it is
   judged. The project can still build main from scratch at night to check the caches.

### The reach check

1. The same check runs before the first review and, if the head or declaration changed, after the reviews.
   Between two rounds of a review only direct checks run.
2. A failure goes to the engineer with every error at once. No agent can ask for the check. On lots the
   engineer waits for a pass on the last commit, or, with reach enabled, a direct build that stopped at
   its limit without an error. On batches the engineer hands in the change and evidence without that wait.
3. It took 108 seconds at the median, and up to 20 minutes where a low definition changed, with other builds beside it.
4. Where both its places on the machine are taken, it goes to the hosted workflow at once. Hosted machines are many and
   slower, and a slow reach check holds back one work alone.

The [contract](fast-checks.md#the-reach-check) gives the declaration and the command. I4 runs before the first
code review. T6 is the second place, after the reviews and before either E1 or the lot steps. They share the versions
of `head` and `reach_declaration` dealt with by a finished run. The walk can tell from the records alone whether
it needs another run. The declaration is the fast table from main, including the hosted jobs and timeout. A change
to another table does not cost a run. A failure writes `reach_failed` for I1, which must commit a fix to run the
check again. Since main moves only after the whole check passes, the engine treats a failure as the work's
until shown otherwise, and three consecutive returns from the same cell bring a mistaken verdict to the owner.
When the check gives no verdict, the engine tries once more on the same head on GitHub. If that too gives
no verdict, it holds the work for the owner with both reasons.
A project without `ci.fast.reach` and a submission without a change skip both places.

The engine also sends a reach check hosted when a direct request is waiting.

### When the machine is away

If the machine cannot be reached or the connection breaks before a result, the engine tries it again after
a minute. If a hosted runner is available the engine announces the switch once and saves the choice before dispatch.
After a restart it follows that same run. Once GitHub confirms that every run of the call was cancelled,
the engine can try the machine again. With no runner configured it holds the call without choosing a workflow.
A command that reported a failure gives a result. A whole check falls back to hosted runs only for a missing verdict or an unavailable machine.
The hosted workflows and their kept builds therefore stay.

### Rust

`docs/fast-checks.md` holds. A direct request builds the crate of the named test and nothing above it; lint and the
crates above are the reach check's. A setting is changed before a crate is split. Whitefoot's compiler, 490,000
lines in one crate, was built again after a change of one function in 13.4 to 14.1 seconds, and in 9.6 to 10.0 with
`lto = "off"`; the parallel front end took 12.3 to 13.7, and optimisation level 1 with `lto = "off"` 11.5 to 12.9.

## Part 2. The queue `mq` and its batches

### How this version runs

The project sets `batches = true` in `[pull_request]` and the owner adds a root on `batch`. Both are needed.
The driver writes `merge_mode` once the current lot releases its turn. The switch stands for the life of the running queue.
A flow written with `root = true` still names the architect. The installation can therefore read earlier versions.

The walk needs an unconditional last cell to recognize an ending. E1 does the admission. In batch mode the walk
skips the lot cells and waits at the disabled merge. The driver's recorded settlement ends the work there. A change to the item's merge hold runs entry again.
Entry tries main alone. A queued head need not be merged into a second, speculative branch to decide admission,
since both outcomes against earlier works put it in the same queue. Gather finds those conflicts in the order
the batch actually uses. The walk applies the shared reach check before E1. A failure sends the work back
to I1. E1 watches both `head` and `reach_declaration`, so a change to either invalidates an offer even
while it waits. E1 checks the forms of the design tree.

B2 asks `Host::verdict` once for the whole manifest. On GitHub the declaration must supply a lot manifest input and
the App must be able to write checks. Check keeps the host's proposed record in `publication` and Land publishes
it on the checked tip after reservation. The local host has only its check command and keeps the result on the
work. The mender uses the installed `run_tests` tool. Its direct builds have a separate directory from the whole check.

The engine defines `whole` and `closed` beside the other shared data. The batch's records also hold the landing commits and repair inputs in `parts`, the list for the agents in
`works`, the last unresolved point in `dispute`, and the tip and outcome in `reservation`. The driver writes
`batch_return` on the engineer's work. A person settling a dispute sends the ruling to the engineer and lets the
work on. This uses the existing message and pause controls. The batch's number changes only after `closed`.

Git can report every conflicting path but the mender needs the files as well. Gather commits the tree with
conflict markers on the disposable batch branch. The mender commits there. Gather takes the resolved tree for
the work's own landing, so the marker commit never lands. Git reads each work's changed paths for the mender
and resets the batch checkout to the assembled tip. A moved base requires a three-way merge to carry a separate
repair forward without bringing back old main. If this conflicts, the old repair cannot safely be applied.
The next whole check judges the new assembly. A change of membership drops repairs.

The driver records each exit in `departures` in the same store step as the change of membership. Each version
lists the works still waiting, those in the batch and the exits since the preceding version. Each exit names
the work and reviewed head, whether it left the queue or a numbered batch, what happened, why and who acts
next. Reopening the store repeats no exit. A closing report summarizes these records.

### From writing to waiting

1. A work branches from main, never from `mq`, which may be red. The reach check and the reviews judge the work's branch
   alone.
2. While it is written, main's moves are not told to it. It takes main in as its first round of writing starts, where it
   needs something main has now, or where it is sent back for a conflict or by a batch. The merge of main asked of an
   engineer when the change is done, and the engine's look at each move of main (I2), are taken out; the forms of the
   design tree that I2 checks are checked at entry and on the assembly. In batch mode `run_tests` checks the branch even
   when it conflicts with main. I1 gives evidence for the change without waiting for a pass on its last commit.
3. **Entering `mq`** is a cell of the engineer's flow in place of M3 to M7. It asks what the check before a merge asks
   today: the reviews passed on this head, any declared reach check passed on this commit and declaration, the protected and
   temporary files are answered for, no hold or question is open. Then the engine tries the merge:
   - It merges: the work waits in `mq`.
   - It conflicts with main: it goes back to its engineer, once. The reviewers look only at what the resolving changed.
     The next time the work enters as in the next case.
   - It conflicts with works in `mq` alone: it stands in the queue unmerged, and the batch's mender resolves it.
4. A waiting work holds no slot. Works that depend on it wait until it is on main. A work that ends without a change
   goes its own way, as today.
5. A hold, a cancel, the owner's word or a message that holds the merge takes a work out of the queue or of the open
   batch until reservation. Lifting a hold lets it enter again. A work that needs writing takes a slot again.
   The last work taken out of a batch closes it.

### The item

Each project may have one item on the flow `batch`, at a root beside the architect's, at the level the installation
gives it. It runs until cancelled and takes no slot. A flow says what its root is for: `architect` or `batch`, and a project has at
most one root of each. Only the architect's root gives the project's order, keeps items and speaks as the architect. The
owner opens, closes and holds the batch item as any item. The architect can help with its waits. Messages
from its lines name those lines. An empty queue leaves the walk waiting at Gather, with no stall or ending.

### The records

`mq` and a batch's branch are made from records and are never the record themselves.

| Datum | Written by | Holds |
|---|---|---|
| `queue` | the driver, as a work enters or leaves | the waiting works in order, each with its head |
| `batch` | B1 | the batch's number, main's commit it begins from, its works in order, each with its head |
| `withdrawn` | the driver, as a work of the open batch is held, cancelled or called back | the works taken out, and why |
| `departures` | the driver | each change of membership and the outcome, reason and next actor for each exit |
| `assembled` | B1 | the tip, or the works assembled so far and their landing commits, both conflicting commits and the commit with markers |
| `whole` | B2 | the result on one assembly, including an incomplete check or a host or machine fault |
| `next` | B5 | the number just closed when another work waits |
| `mend` | B3 | its commits, what each changes and why, the works it leaves out; or that it gives the batch up |
| `mend_talk` | B3 and B4 | their dialogue on the mends: B4's points, B3's answers |
| `mend_ok` | B4 | its verdict on every mend `assembled` holds |
| `closed` | B5 | what became of each work: on main, or back in the queue; and main's new head. It ends the batch |

A new version of `batch` or `assembled` makes void what was judged before it. The works of an open batch are kept apart
from the queue, so that new arrivals change nothing of it.

In `flow.toml`, `[batch]` names the action (`mend`), referral (`dispute`) and approval (`mend_ok`).
The compiler checks who writes each, the dialogue they share and which acts watch them. The order of
the watches has no meaning.

### The flow

| Cell | Who | Runs when | Does |
|---|---|---|---|
| B1 Gather | engine | `queue` holds a work and no batch is open; in an open batch, a new `mend` or `withdrawn`, or main moved by another hand | opens a batch of at most 12 works, or goes on with the open one; assembles its works and mends in order on main |
| B2 Check | engine | `assembled` holds every work | runs the whole check on it |
| B3 Mend | agent | `assembled` names a conflict, `whole` reports a failure, or `mend_talk` has a point of B4 | resolves, mends, answers, or leaves a work out |
| B4 Review | agent | a new `assembled` that has every work and holds a mend, or an answer of B3 in `mend_talk` | judges every mend in it |
| B5 Land | engine | `whole` all passed on `assembled`, and `mend_ok` is yes where it holds a mend; or the batch has no work left, or is given up | lands or lands nothing, and writes `closed` |

A batch with no conflict and no failure goes B1, B2, B5, and no agent is paid for. After each `mend` B1 assembles again and goes
on to the next conflict or to the end, so B2 never judges a part. After `closed` the walk is at B1 again: it begins the
next batch or, the queue empty, waits for the driver's next `queue`. No timer holds a batch back for more works.

### B1 Gather

1. Each work is one landing as in a lot today, by the project's way of merging, with its title, item and pull request. A
   conflict B3 resolved is part of that work's landing.
2. What B3 mends beyond conflicts is one more commit after them, under the batch item's number. A project whose scripts
   read the landings, as Whitefoot's `lot_manifest.py` does, is taught this form before its first batch.
3. Works put first by hand go first, then the project's order. Gather watches `next` as well as `queue`.
   When twelve of thirteen land, the thirteenth starts a batch even if the queue has no new version.
4. Where the batch is assembled again, a conflict resolved before is resolved the same way where the same two sides
   meet, and is otherwise given to B3 again. The mends are kept where the works are the same, and dropped where a work
   left, since they may hold a part of it; B3 makes anew what `whole` still needs.
5. An omission or dispute may name only works still in the batch. If a withdrawal takes a work out
   after the driver accepts the instruction, gather skips that name and carries out the rest.

### B2 Check

1. The project's declaration says which full workflows the command answers on the machine. The others
   start hosted at the same time. The project decides which paths each job checks. For Whitefoot the proofs run on the machine, since every
   waiting work waits for them and a batch builds them several times: hosted they took 57 minutes at the median, there 2
   to 20. The compiler's checks, Windows, macOS and the sanitizers run hosted.
2. It has passed when each check the declaration lists for these paths reported and passed. A check that is missing, was
   skipped without the declaration's leave, or ran on another commit has not passed.
3. Hosted checks keep the lot's rules for trying failed tests again. A failure reported by the machine
   goes straight to the mender. A project that retries unsteady tests there does so in the command.
4. After a mend every check runs again, on the files built before; only what the mend reaches is built.
5. A failure main has too is mended by B3 as any other, so a red main never waits for a repair that waits behind it. A
   fault of the machine or of GitHub is recorded as `fault`. A check without a verdict is `incomplete`. Both
   leave the check to retry. Only a failure (`no`) sends the check to the mender. A pass is `yes`, or
   `review` if the assembly contains a mend.
6. On the assembled commit the engine checks the forms of the changed design tree and the uniqueness of names
   across its files. It reports any faults as failures before asking the host to build.
7. The host records requests and receipts as for a lot. After a restart the same check can follow a
   run by its receipt even before the host lists it.

#### The machine command and the published record

For example, Whitefoot could add these keys to the existing tables of `wf-agents.toml` on main.
Keep all required workflows in `ci.full.workflows`, including `proof.yml`. Here `lot` and `checks`
are example workflow inputs, `proof` is a hosted fast job and `bin/check` is the installed command.
Use the names the project provides. The installation supplies the same SSH destination as for direct calls.

```toml
[pull_request]
batches = true

[ci]
lot_input = "lot"

[ci.fast]
direct = "bin/check"
checks_input = "checks"

[ci.fast.reach]
checks = ["proof"]
too_long = "30m"

[ci.full.whole]
workflows = ["proof.yml"]
too_long = "40m"
```

GitHub batches need the first two keys and permission for the App to write checks. They publish
even if `ci.full.publish_runs` is off for lots. The fast and whole additions are optional. Name each
whole workflow once, from `ci.full.workflows`. Give a positive limit in whole seconds or longer.
Without `ci.full.whole` or without a machine the full check stays hosted. Only a batch uses the table.
The engine supplies the kind and enforces the time limit.

The engine pushes the assembly and runs the direct executable with the word `whole`. Use the
[direct request and JUnit format](fast-checks.md#direct-checks), including the work lock, attempt
counter and replay of a finished call. Here `work` is the batch root's work. Use a separate whole-build
directory keyed by repository, installation and work. Keep it across mends. A new assembly gets a new
call. A retry of the same check keeps its call even across a restart. Here are the fields with shortened IDs.

```json
{"repository":"wf-checks/owner/name.git","installation":"00000000-0000-0000-0000-000000000001","work":8,"attempt":4,"call":"40c082383c485ac1948bc6dc56ed8356","commit":"222…","base":"aaa…","tests":[],"checks":["proof.yml"],"seconds":2400,"test_seconds":null}
```

`base` is the commit of main the batch began on. Report a case in the `checks` suite for each workflow
file. A pass needs exit zero, every named check passed and `wf.deferred` zero. A reported failure or a
unit that did not build goes to the mender, even if SSH lost the exit status after a complete report
for this call and commit. A restart keeps the saved verdict and its source across machine settings changes.
If the command gives no verdict, the engine saves the hosted choice before dispatch. An unreachable
machine shares the direct calls' minute of backoff. With no runner configured the check can try the
machine again. After dispatch it can do so only once GitHub confirms cancellation for every fallback
workflow and no replacement awaits listing.

After reservation the GitHub App publishes the check run on the exact tip. Its output text is compact
JSON. All-hosted batches keep [version 1](installing.md). Version 2 keeps the same manifest and SHA-256
of its compact bytes. In declaration order, `runs` has one entry per full workflow. A hosted entry names
the run ID and attempt. A machine entry names the SSH alias and the call that passed. Multiple workflows
can share a call. This example adds whitespace for reading.

```json
{
  "version": 2,
  "manifest": {
    "version": 1,
    "base": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    "works": [
      {"work":31,"item":71,"head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","commit":"1111111111111111111111111111111111111111"},
      {"work":12,"item":52,"head":"cccccccccccccccccccccccccccccccccccccccc","commit":"2222222222222222222222222222222222222222"}
    ],
    "tail": "2222222222222222222222222222222222222222"
  },
  "sha256": "99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed",
  "runs": [
    {"workflow":"full.yml","run":7,"attempt":1},
    {"workflow":"proof.yml","machine":"builder","call":"40c082383c485ac1948bc6dc56ed8356"}
  ]
}
```

Before skipping a check verify the App, tip, manifest, digest and complete workflow list. Check hosted
attempts as for version 1. Accept machine entries only for declared whole workflows on a trusted machine.
On a missing, conflicting or unknown record, run the checks.

After confirming the push, the engine skips promotion if main has moved past the batch. It checks main
again after taking the machine slot. If the tip still heads main, it asks the same command for `main`
with the same repository, installation, work, commit and call and a new attempt. The installed
command finds the whole-build directory from the work and invokes Whitefoot's `main <commit> <directory>`.
Accept only that commit's completed build. Make replay safe. The engine allows one minute, reports a
failure on the batch item and closes the batch either way. An all-hosted check has no build to promote.

### B3 Mend

1. A new session for each batch, and none of an earlier one. It goes on until the batch lands.
2. It is given a list: for each work its item's title, its description of the change and the files it changed. It reads
   the background, the plan and the diff of those in a conflict or a failure through the tools; twelve plans whole would
   fill its context.
3. It has direct checks on the batch, in a directory apart from the one B2 judges in.
4. It may not change a statement to be proved, a test's expectation or a protected file to make a check pass. B5 looks at
   each resolution against its marker commit and the combined repair against the last work’s landing. A change to
   a protected or temporary file or an expected value goes back to B3. This also applies if the project
   changes its file rules between checking and landing. No engineer's work is withdrawn for a mend.
   Each engineer's approvals stay with that work. The mender answers only for the repair.
5. **Leaving a work out.** It leaves a work out where the mending would change what the item asks, or where the work
   contradicts main or another work; of two that contradict each other, the later one. The works that depend on it by
   their items go too. Others that used what it brought are found by the check of what is left.
6. A work left out goes back to its engineer with the reason, as a send-back that runs I1. The architect is told. At the
   second time in the work's life it waits for the architect, or the owner where the architect's answers are off, to let
   it on, change the item or cancel it.
7. One count holds a batch: after four mends without a pass B3 must leave out the works that still fail. Where it cannot
   name them it writes in `mend` that it gives the batch up, which runs B5 alone: B5 closes it without a push, puts each of its works back in the queue once and in
   order, and the item waits for the overseer before it opens another.

### B4 Review

It is another session, new for each batch, at least at B3's level, given what B3 was given. It reads what B3 wrote and
the works it touches: was a statement, a definition, a test or a rule weakened; does each work still do what its item
asks; is each conflict resolved for both sides. B3 may answer a point in their dialogue alone if the branch still has the checked tip.
A changed tip must come back as a mend for assembly, checking and review. A conflict or failed check
always needs a fresh action, even if an earlier mend is on record. Every accepted action runs Gather,
even when the agent marks its meaning unchanged. The driver discards a rejected action before asking
for a correction. A later answer in the dialogue cannot put that action back.
Where they still disagree after two exchanges, the work in question leaves the batch and waits for the architect, or the
owner where the architect's answers are off. That is not counted as left out. Whoever decides writes how the point is to
be settled, and the work goes to I1 with it and with B3's mend to read. No mend of one batch is carried into another.
A dispute that belongs to no work of the batch, as over a failure main had before, gives the batch up, and the same
person decides how that failure is mended.

### B5 Land

1. In one step of the store it looks once more that nothing was withdrawn since `assembled`, and at each work (its head
   the one checked, every file answered for), and records in all of them that the landing is under way. Where one does
   not hold, none is recorded: the driver writes that work into `withdrawn` with the reason, which runs B1, and the work
   goes to the cell of its engineer that the reason names. The reservation covers every member and the batch
   item together. Until it is settled the driver refuses a message that holds a merge, a hold, reopening a
   dependency, marking a member merged by hand, or cancelling a member or the batch item.
2. It publishes the result on the commit, in a form that names, for each check, the machine or the hosted run that
   passed. The workflows of a push to main read it and do not run again; until a project's scripts read this form, they
   run.
3. It moves main by one push that holds only where main is still the commit the batch began from. The attempt and what
   became of it are recorded, and each outcome has one way on:
   - It landed. Each work ends as merged once. The timing history counts one whole check on the landed tip,
     even when a final mend follows the works. A restart reconstructs the same count.
   - Main had moved: the records of 1 are taken back, and B1 assembles the batch again on the new main.
   - It, or the publishing before it, was refused with main unmoved: the records of 1 are taken back, and the item says the refusal and waits. It
     tries again once someone lets it on.
4. After a restart, or an answer that never came, it reads main's history. The landings are there: it landed. They are
   not, and main is still where the batch began: it goes on from 2 where the records of 1 stand, and else goes on
   waiting. Otherwise main had moved. If Git cannot read the history, the reservation stands until a
   later read settles it. A push can have landed even when a later commit now heads main.
5. The engine asks the command to promote a passing machine build as described above. If promotion fails
   or the batch ran entirely hosted, the project is responsible for bringing main's build up to date.

## What the page shows

A waiting work says "waits in mq, 5 before it" or "in batch 12, being mended", and is green only once on main. The batch
item shows the batch open, its works, what failed, what was mended and who was left out, and the batches before. The
System view counts each work landed, as now, and the time from the last review to main.

## What it can carry

The machine carries the small requests of many works, not the large ones of a few. On 2026-12-30 the first real works
got their answers in 4 to 12 seconds once they had taken in main and built their own modules. Then 40 works, each
joined with main, asked at once, six at a time. The processors were full (a load of 110 to 120 on 32 threads, with 20
GB of memory free): 22 of the first 31 requests stopped at their limit, half waited 9 minutes or more, and a reach
check ran out of its 30 minutes. Asked again, half still stopped at the limit.

The requests differ widely. Of 306 hosted fast checks of proofs on 2026-12-29 and 30, 56% had at most 1,500 seconds of
modules to build, and together 2% of all the building; the other 44% had 98%. So the command estimates each request
from the kept module times and hands the large ones over. Hosted machines divide them among several, and there are
enough of those now that the small requests are gone from them. A reach check builds much of the model (1,971 of 3,739
modules for one work, 12 minutes of the whole machine), so one runs at a time and the rest go hosted.

Before the slots of a project are raised, direct, reach and whole checks are run together and their waits, processor
time and writes read. Slots go up while nine in ten direct requests begin within 2 seconds.

## Moving over

1. Install the joined engineer and batch flows. Prepare the workflows, manifest reader and App as in
   [Using the merge queue](installing.md#using-the-merge-queue). Direct, reach and machine whole checks
   are separate choices. They can be installed before switching.
2. Add and open the project's batch root and enable `pull_request.batches` on main. Once both are present,
   no new lot begins. The open lot lands or fails. A work paused with an unanswered push can take its
   turn again to settle it. Then waiting works go through entry. The two ways never merge at once.
3. To return to lots, stop starting works. Finish or cancel all the project's engineer works, including
   paused ones. Wait for the queue to empty and the last batch to close with its push settled. Set
   `batches = false` on main, cancel the idle batch item and restart the engine before starting new works.
   Holding the item or clearing the setting alone leaves the recorded switch in force.

The decisions this changes: a-project-has-one-root, an-engineer-merges-main-only-where-it-must,
a-run-that-changes-the-code-takes-main-in, a-project-checks-and-merges-a-lot-at-a-time and those of the lot after it,
the-check-judges-the-commit-that-lands, a-red-the-change-did-not-make-is-not-sent-back,
a-cancel-meeting-a-merge-under-way-is-refused, tests-run-where-the-host-checks.

## How it is judged

For works of like size, against the figures in "Why": seconds from a direct request to its answer; hours from start to
merge and from the last review to main; checks and dollars for each work; works landed and left out by batch, and why;
what the reach check found and what only the batch found; what B4 found. If over a quarter of the works entering `mq`
conflict with main, taking main in before the reviews is weighed again.
