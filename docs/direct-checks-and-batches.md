# Direct checks and batches

How finished works are merged many at a time by an item that mends what they break together, and how the machine the
engine reaches over ssh answers that item's checks. Every work's own checks run on GitHub. The engine runs the three checks below.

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
| Named | while writing, as the engineer asks, on GitHub | the files changed and the tests named | faults where the work is being written | the engineer |
| Alone | the engine, on GitHub, before the first review and again if needed before `mq` | the full workflows on the work's own commit | what the work broke anywhere | the engineer |
| Whole | the engine, on a batch, on the machine where the project says so | every check a merge needs | what the works break together | the batch's mender |

## Part 1. Direct checks and the check of a work alone

### What the engine does today

A project whose main declares the executable and whole workflows, and whose installation gives an ssh name and a slot
count, has a batch machine. What the batch's agents name in `run_tests` runs there, as the batch's whole check does,
and nowhere else. Another work's request goes to GitHub, and so do lots. Projects sharing an ssh name share the slots.
Only one call per work can ask for a machine slot at a time. The machine takes waiting calls in arrival order.
The engine applies a new slot count and wakes waiters only when it accepts the settings. It records both waits
apart from the run. The mender may name the full workflows the machine runs whole beside its checks. It asks for a
measurement, a workflow of its own or a job's log in a request apart, since GitHub runs those.

[Direct checks](fast-checks.md#direct-checks) gives the settings and the command's input and output. The engine
sends a small supervisor in the same ssh command. The project's installed program sets up the sandbox and the work
directory. It builds what changed since the last passing check or the base, the names asked for and what they need.
The engine keeps the destinations used by each work in its data directory. At the end it asks every one to
remove the directory, even if disabled since. It releases the repository lock first and allows a minute in all.
It clears the work's saved calls.

### The machine

1. The installation names the machine, not a project: its ssh name, the requests it answers at once, and which projects
   use it. Its processors are one pool, so its limits are one too.
2. The project's declaration names the command that answers a request. The command is main's; what it builds is the
   commit's, as with the hosted workflow.
3. The engine counts `run` and `whole` separately per ssh alias. The installation sets `slots` for direct calls.
   One whole check may run at a time. The installed command sets memory limits and processor weights.
4. The installed command must give a request a sandbox (`bwrap`) with no network, no home directory, the toolchain and main's build read-only, and
   its own work's directory. Proofs and tests are programs an agent wrote (principle agent-writing-is-data), and one
   that could write another work's directory, main's build or a batch's could turn a red check green. Only a passing `whole` may mark the batch build ready. Any further write first clears that mark.
   Only `main` may promote it.

### Build machine readings

The engine keeps one SSH channel per distinct `github.direct.ssh` name. It uses the checks' client and
control socket. Starting Python once lets it keep the previous counters without starting a program at
each reading. It reads Linux counters every two seconds. A lost channel retries after one second,
then twice as long each time up to a minute. This never changes where checks run.

The engine writes one row per machine with each of its own minute samples. Both live as long as the store.
A minute with no reading has no row. A stop loses only the unfinished sample. Each row gives the reading count,
mean and peak CPU across all threads, mean load, thread count, peak memory in use and total memory. Memory in use
excludes available memory. A tick marks a minute in which all active programs stalled for memory for at least
one percent of a reading. Disk wait gives mean and peak full I/O pressure. The engine keeps mean bytes read
and written per second on the device holding home, and the last free space it saw.

The System charts read both sets of minutes over the same connection apart from the loop. Each page gives the
minutes that ended in its time range. Build machine breaks the lines at missing minutes. When several minutes
share a pixel, the line gives their mean weighted by reading count. Light shading shows the highest value.
For memory the values are minute peaks, and for disk rates they are minute means. The disk's scale reaches at
least 100 MB/s, so an idle disk's own small writes stay flat.

Repair checks are the checks agents ask for while mending a batch. Merge checks are whole checks of a batch.
The page gets both from the works' records. The job names `direct` and `whole` give the kind. Each job gives
the machine, request time, wait, run and verdict. The engine holds checks still running in memory. Each page
a run reaches gives the whole bar. Green passed, red failed and grey runs or ended without a verdict. Point at
the bar to see the wait. The project choice leaves both rows and the machine readings alone.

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
4. A direct request has as long as the batch's whole check on the machine. The command must report the file it was
   building before that stop if it can. A hard stop gives the time limit alone. Of 417 builds of proofs, half took 6
   seconds or less, 72% took 10 or less and 90% took 38 or less.
   The command answers every request itself.
5. The result says how many files above the change were not built.

### Directories

1. Each work has a directory, begun as a copy of main's build that shares its blocks, and removed when the work ends.
   One is about 8 GB as counted, of which only what the work changes takes new room.
2. A build sees its directory at the same path whichever work it is; the caches of rustc are void at another path
   (`docs/fast-checks.md`, principle 2). The sandbox gives it that path.
3. The installed command can promote the last passing build of a landed batch by one rename.
4. A build is taken as main's only from the batch's own directory, which no program of a work can write while it is
   judged. The project can still build main from scratch at night to check the caches.

### The check of a work before a batch takes it

1. In a project that merges in batches the engine runs the full workflows of `[ci.full]` on each work's own commit,
   against the commit of main it stands on. Each workflow picks its checks by the paths the work changed. A batch then
   finds only what comes of joining works.
2. It runs before the first review and, if the head has changed, after the reviews. Between two rounds of a review only
   named checks run.
3. A failure goes to the engineer with every error at once. No agent can ask for the check. The engineer hands in the
   change and evidence without waiting for a pass on the last commit.
4. It runs on GitHub. Hosted machines are many and slower, and a slow check holds back one work alone.

The [contract](fast-checks.md#the-check-of-a-work-before-a-batch-takes-it) gives the details. I4 runs before the first
code review. T6 is the second place, after the reviews and before E1. They share the versions
of `head` and `reach_declaration` dealt with by a finished run, so the walk can tell from the records alone whether
it needs another run. `reach_declaration` is the list of the workflows on main. A change to another part of the
declaration does not cost a run. A failure writes `reach_failed` for I1, which must commit a fix to run the
check again. What fails on the commit of main as well passes here, and the batch mends it on the newest main.
A project that merges in lots and a submission without a change skip both places.

### When the machine is away

A batch is checked where its mender tries its repairs, and no check goes to GitHub instead. A repair tried in one place
and judged in another fails again, and two ways are two things to keep right.

If the machine cannot be reached, or answers with no verdict for a fault of its own, the check waits. The engine tries
again after pauses that grow, and never within a minute of a lost connection. The batch item says why it waits, and
once the wait is long `wf-agents wait` tells the overseer. A lost connection asks for the same call again. An answer
without a verdict gets a new call, so that the command does not repeat its saved answer.

### Rust

`docs/fast-checks.md` holds. A direct request builds the crate of the named test and nothing above it; lint and the
crates above are the full workflows'. A setting is changed before a crate is split. Whitefoot's compiler, 490,000
lines in one crate, was built again after a change of one function in 13.4 to 14.1 seconds, and in 9.6 to 10.0 with
`lto = "off"`; the parallel front end took 12.3 to 13.7, and optimisation level 1 with `lto = "off"` 11.5 to 12.9.

## Part 2. The queue `mq` and its batches

### How this version runs

The project sets `batches = true` in `[pull_request]` and the owner adds an item on the flow `batch`. Both are needed.
The driver writes `merge_mode` once the current lot releases its turn. The switch stands for the life of the running queue.
A flow written with `root = true` still names the architect. The installation can therefore read earlier versions.

The walk needs an unconditional last cell to recognize an ending. E1 does the admission. In batch mode the walk
skips the lot cells and waits at the disabled merge. The driver's recorded settlement ends the work there. A change to the item's merge hold runs entry again.
Entry merges nothing. It judges the work's own commit against the commit of main the work holds, since a
conflict with main or with another work is the batch's to resolve. The walk applies the check of the work's own commit before E1. A failure sends the work back
to I1. E1 watches both `head` and `reach_declaration`, so a change to either invalidates an offer even
while it waits. E1 checks the forms of the design tree.

B2 asks `Host::verdict` once for the whole manifest. On GitHub the declaration must supply a lot manifest input and
the App must be able to write checks. Check keeps the host's proposed record in `publication` and Land publishes
it on the checked tip after reservation. The local host has only its check command and keeps the result on the
work. The mender uses the installed `run_tests` tool. In Whitefoot its direct builds share the batch directory with the whole check.

The engine defines `whole` and `closed` beside the other shared data. The batch's records also hold the branch's
commits, the mender's resolutions and its repairs in `parts`, the list for the agents in `works`, what each failed check
printed in `whole_output`, and the tip and outcome in `reservation`. The batch's number changes only after `closed`.

The branch of the batch is what lands. Its form is written once, in `flow/agents/rules/batch.md`, which both agents are
given, and `crates/carry/src/batch_branch.rs` reads and writes that form. A test holds the fixed words of the two
together. `parts` keeps each resolution with the two sides and the base it was made for, so it serves again wherever
the same sides meet.

The driver records each exit in `departures` in the same store step as the change of membership. Each version
lists the works still waiting, those in the batch and the exits since the preceding version. Each exit names
the work and reviewed head, whether it left the queue or a numbered batch, what happened, why and who acts
next. Reopening the store repeats no exit. A closing report summarizes these records.

### From writing to waiting

1. A work branches from main, never from `mq`, which may be red. The full workflows and the reviews judge the work's
   branch alone.
2. While it is written, main's moves are not told to it. It takes main in as its first round of writing starts, or where
   it needs something main has now. The merge of main asked of an
   engineer when the change is done, and the engine's look at each move of main (I2), are taken out; the forms of the
   design tree that I2 checks are checked at entry and on the assembly. In batch mode `run_tests` checks the branch even
   when it conflicts with main. I1 gives evidence for the change without waiting for a pass on its last commit.
3. **Entering `mq`** is a cell of the engineer's flow in place of M3 to M7. It asks what the check before a merge asks
   today: the reviews passed on this head, the full workflows passed on this commit, the protected and
   temporary files are answered for, no hold or question is open. The work then waits in `mq` as it stands. Nobody
   merges it with main before a batch does, so no conflict sends it back to its engineer.
4. A waiting work holds no slot. Works that depend on it wait until it is on main. A work that ends without a change
   goes its own way, as today.
5. A hold, a cancel, the owner's word or a message that holds the merge takes a work out of the queue or of the open
   batch until reservation. So does closing its item alone. Lifting the hold or opening the item lets it wait again as it
   is. Closed together with the batch item, as by Stop, it stays in the open batch. A work that needs writing takes a
   slot again.
   The last work taken out of a batch closes it.

### The item

Each project may have one item on the flow `batch`. It stands under the architect's root, as its first dependency, and
opens, closes and holds by the one rule every item follows. It runs until cancelled and takes no slot, and nothing waits
for its end. The engine finds it by its flow. Messages from its lines name those lines. An empty queue leaves the walk
waiting at Gather, with no stall or ending.

### The records

`mq` and a batch's branch are made from records and are never the record themselves.

| Datum | Written by | Holds |
|---|---|---|
| `queue` | the driver, as a work enters or leaves | the waiting works in order, each with its head |
| `batch` | B1 | the batch's number, main's commit it begins from, its works in order, each with its head |
| `withdrawn` | the driver, as a work of the open batch is held, cancelled or called back | the works taken out, and why |
| `departures` | the driver | each change of membership and the outcome, reason and next actor for each exit |
| `assembled` | B1 | the base and the tip; the works still to merge in their order, a commit of main still to merge, the repairs that no longer apply and the commit B4 last judged |
| `whole` | B2 | the result on one assembly with the name of everything that failed, or an incomplete check or a host or machine fault |
| `whole_output` | B2 | what each failed part printed |
| `next` | B5 | the number just closed when another work waits |
| `mend` | B3 | `done` once every merge and repair is committed, or `check_again` for a failure a repeat does not show; the engine puts the tip before it |
| `mend_talk` | B3 and B4 | their dialogue on the mends: B4's points, B3's answers |
| `mend_ok` | B4 | its verdict on every mend `assembled` holds |
| `closed` | B5 | what became of each work: on main, or withdrawn; and main's new head. Its value says where the build that passed did not become main's. It ends the batch |

A new version of `batch` or `assembled` makes void what was judged before it. The works of an open batch are kept apart
from the queue, so that new arrivals change nothing of it.

In `flow.toml`, `[batch]` names the action (`mend`) and approval (`mend_ok`).
The compiler checks who writes each, the dialogue they share and which acts watch them. The order of
the watches has no meaning.

### The flow

| Cell | Who | Runs when | Does |
|---|---|---|---|
| B1 Gather | engine | `queue` holds a work and no batch is open; in an open batch, a new `mend` or `withdrawn`, or main moved by another hand | opens a batch of every work in the queue, or goes on with the open one; merges the works that merge cleanly and names the others |
| B2 Check | engine | `assembled` holds every work | runs the whole check on it |
| B3 Mend | agent | `assembled` names works that conflict, `whole` reports a failure, or `mend_talk` has a point of B4 | merges, mends, answers |
| B4 Review | agent | a new `assembled` that has every work and holds a mend, or an answer of B3 in `mend_talk` | judges every mend in it |
| B5 Land | engine | `whole` all passed on `assembled`, and `mend_ok` is yes where it holds a mend; or the batch has no work left | lands or lands nothing, offers the promoted build where declared and writes `closed` |

A batch with no conflict and no failure goes B1, B2, B5, and no agent is paid for. After each `mend` B1 assembles again. Works
that conflict go to B3 without a check, so B2 never judges a part. After `closed` the walk is at B1 again: it begins the
next batch or, the queue empty, waits for the driver's next `queue`. No timer holds a batch back for more works.

### B1 Gather

1. The works of a batch are fixed as it opens. Later ones wait for the next. On the newest main Gather merges in order
   every work that merges cleanly and puts the others aside. It then tries those again in order and gives B3 all that
   still conflict at once.
2. Each work is one merge commit whose second parent is the work's head, so GitHub shows each pull request merged as the
   branch lands. Works put first by hand go first, then the project's order.
3. Gather takes up what B3 hands in as it stands and adds to it. If main moved by another hand, its new commit is merged
   after the works. Where that conflicts, B3 makes the merge.
4. Where a work is withdrawn the branch is written anew on the newest main. A resolution serves again wherever its two
   sides meet. Each repair is applied again in order, but one whose line `Touches:` names the withdrawn work, or that no
   longer applies, is given up, and `assembled` names it for B3.
5. If the build of the last batch did not become main's, Gather asks for it once more as it opens the next.

### B2 Check

1. The project's declaration says which full workflows the command answers on the machine. The others
   start hosted at the same time. The project decides which paths each job checks. For Whitefoot the proofs run on the machine, since every
   waiting work waits for them and a batch builds them several times: hosted they took 57 minutes at the median, there 2
   to 20. The compiler's checks and the sanitizers of Linux run there too. What needs Windows or macOS runs hosted.
2. It has passed when each check the declaration lists for these paths reported and passed. A check that is missing, was
   skipped without the declaration's leave, or ran on another commit has not passed.
3. Every workflow runs to its end, so B3 has every failure at once. No red workflow calls off another, as it does for a
   lot. Hosted checks keep the lot's rules for trying failed tests again. A failure reported by the machine
   goes straight to the mender. A project that retries unsteady tests there does so in the command.
4. After a mend every check runs again, on the files built before; only what the mend reaches is built.
5. A failure main has too is mended by B3 as any other, so a red main never waits for a repair that waits behind it. A
   fault of the machine or of GitHub is recorded as `fault`. A check without a verdict is `incomplete`. Both
   leave the check to retry. Only a failure (`no`) sends the check to the mender. A pass is `yes`, or
   `review` if the assembly contains a mend.
6. On the assembled commit the engine checks the forms of the changed design tree, the uniqueness of names
   across its files, who made its commits and the files a mend may not change. It says what it finds together with what
   the host finds.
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

[ci.full.whole]
receive = "take-build.yml"
workflows = ["proof.yml"]
too_long = "40m"
```

GitHub batches need the first two keys and permission for the App to write checks. They publish
even if `ci.full.publish_runs` is off for lots. The fast and whole additions are optional. Name as many workflows as
the machine can run whole, each once, from `ci.full.workflows`. Give a positive limit in whole seconds or longer. The
limit is for all of them together, and for whatever the mender names.
The workflows of the table run on the machine alone, and the others hosted beside them, as those that need another
system. A project without `ci.full.whole`, or an installation without a machine, checks its batches hosted: that is its
declaration. Only a batch uses the table.
The engine supplies the kind and enforces the time limit. Omit `receive` to keep the promoted build on the machine alone.

The engine pushes the assembly and runs the direct executable with the word `whole`. Use the
[direct request and JUnit format](fast-checks.md#direct-checks), including the work lock, attempt
counter and replay of a finished call. Here `work` is the batch item's work. Use the batch's own build
directory keyed by repository, installation and work. Keep it across mends. A new assembly gets a new
call. A lost connection and a restart keep the call of the check. Here are the fields with shortened IDs.

```json
{"repository":"wf-checks/owner/name.git","installation":"00000000-0000-0000-0000-000000000001","work":8,"attempt":4,"call":"40c082383c485ac1948bc6dc56ed8356","commit":"222…","base":"aaa…","tests":[],"checks":["proof.yml"],"seconds":2400,"test_seconds":null}
```

`base` is the commit of main the batch began on. One request names every workflow of the table and one reply answers all.
Report a case in the `checks` suite for each workflow file, and each failed test as a case of its own suite. A workflow
passes by its own case, where `wf.deferred` is zero. A reported failure or a unit that did not build goes to the mender,
even if SSH lost the exit status after a complete report for this call and commit, and even if another workflow has no
verdict. With nothing failed, a workflow with no case, or one skipped or not started, is no verdict, and so is a failed
exit or a stop at the time limit that names nothing. Say in the `skipped` message what the machine lacks, such as a
toolchain: the batch item shows it. The check then waits for the machine and runs whole again, as "When the machine is away" says. A second
stop at the time limit on the same commit goes to the mender as a failure of the workflows without a verdict.
A restart keeps the saved verdict even across a change of the machine's settings.

The mender may name the same workflows among the `checks` of `run_tests`. They go with its other checks in one `run`
request, and the command runs each whole.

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
command finds the build by work. Whitefoot checks the commit, call, passing reply and directory inode
before it exchanges that directory with main's.
Accept only that commit's completed build. Make replay safe. The engine allows one minute, reports a
failure on the batch item, closes the batch either way, and asks once more as the next batch opens. A check with no part on the machine has no build to promote.

#### Sending a promoted build

B5 (or B1 on a second try) records the offer after the machine confirms promotion. This is an effect of
promotion. No work waits for it and no verdict depends on it. A flow cell after Land would hold up Gather
and could not resume the transfer while the queue was idle. The host carries the offer out alongside its
watch of main. Its direct records hold one request per repository and installation, the last dispatch
attempt and the commit dealt with. A new promotion replaces the request and interrupts the transfer.
The host checks main again before uploading and before dispatch. It drops an older request when main moves.

The project names the receiver in `ci.full.whole.receive`. The same installed executable that answered
`main` answers two read-only calls on the same SSH connection. Neither takes a check slot or the work lock.
They get the fields of `main` except `attempt`. Pin the promoted directory for each read and refuse another
commit. Keep stdout for the answer. A closed pipe or a time limit stops the command as for a check.

1. `index` gets `caches`, the cache keys on main, newest first. Answer `{"skip":true}` for an existing
   build, `{}` for a whole build or `{"run":123,"artifact":"name"}` for the one text file needed to compare
   the two. The engine asks GitHub for this artifact. The machine never gets a GitHub credential.
2. `pack` gets the requested `artifact` name if any and its text in `index`, or null without a usable copy.
   Write the pack itself. These two SSH calls let the project choose the index before the engine reads it.
   Only the small choice has to fit in memory with the index. The engine streams the pack to disk.
3. The App needs contents write and Actions read and write. It creates a draft release and uploads
   numbered parts of at most 1,900,000,000 bytes. Each part needs a separate upload for GitHub's asset limit.
   The host records the draft number at creation. A stopped upload resumes from the file on disk and the
   parts GitHub marks as uploaded. An interrupted upload can leave the name taken. The host deletes that
   unfinished part by ID before sending it again. A lost creation reply needs a lookup by the exact tag
   and the App's bot login from its check on the commit. Delete only that recorded draft, checking
   the tag and draft flag.
4. The workflow runs on main with string inputs `commit`, `release` (the ID), `sha256` of the joined parts and
   `call` (the whole check's call). Put both `call` and `release` as words in the run name. Check the sender,
   commit, draft tag `wf-build-<call>` and digest before use. Delete the draft even on failure.
5. The host records the run number at dispatch and follows that run. With no number it searches from a
   minute before dispatch for clock skew. It allows the installation's start interval for a missing run.
   An incomplete search cannot justify another dispatch. A successful run must have exactly one passing
   result step, `Build kept` or `Build refused`. The host records either as final. The extra jobs request
   tells those results apart. Infrastructure failures use the engine's delays and eight retries across
   restarts. On the next failure the sender saves the notice and waits for the loop to keep the work
   observation before marking the transfer unresolved. A restart repeats only the notice. The loop recognizes
   the same work and words, which include the call. Nothing asks for a rebuild.

Whitefoot installs `.github/direct-check` with `proof-sources.pl` and `actions/proof-restore/{lake.sh,index.py}`
beside it in the same layout. The machine records whether it ran and passed the full proof in the promoted
call. Without that mark, `index` answers skip and `pack` refuses. A formal whole save uploads the index
as an artifact named by the cache key. The key names its run and attempt. The sender uses `live_entries`
as the reader does. A missing index, a difference over 600 MB or a key that still exists after dropping
out of the ten live differences calls for a fresh whole build.

Only the download job can write repository contents. It runs no checkout and leaves the verified pack in
an artifact. As soon as the receiver ends, a job with no checkout deletes that artifact by number. It
expires after one day if cleanup fails. The read-only job checks the App's batch record including the
machine and call, applies a difference only to its exact anchor and asks Lake about all default targets.
It drops the executables before saving, as the formal writer does. Lake's exit 3 refuses the build.
Other failures need another try.
On a verified machine pass the push needs neither the proof stages (coverage, build, theorems, runs and
syntax) nor the cleanup regression. The machine ran them where in scope. A hosted pass keeps its cache fill.
Without a verified record the ordinary checks still run.

On 2027-01-01 at `41f764dee7`, packing 12 GB took 11 seconds, uploading 2.63 GB in two parts took
169 seconds and fetching and unpacking took 111 seconds. Lake found all 12,902 jobs current. An earlier
difference was 97 MB. Rebuilding took 26 to 40 minutes a batch and 87 minutes after a configuration change.

### B3 Mend

1. A new session for each batch, and none of an earlier one. It goes on until the batch lands.
2. It is given names: the works, what conflicts and what failed. It reads the items, the branch and what a check printed
   itself, through git and `query`. Nothing it is given grows with what a command printed or with the size of a change.
3. It has direct checks on the batch. Where they share B2's directory, a new build clears B2's mark first.
4. It makes every merge asked of it, in the order given, and then the repairs, each a commit, by the rules of the branch.
   It hands all in at once with `mend`. The engine checks the form as the round ends and says what does not hold.
5. It may not change a statement to be proved, a test's expectation or a protected file to make a check pass. In a
   conflict in such a file every line must come from one of the two sides, and each line both hold must stay. The engine
   checks each resolution against its two sides, and a later repair of the file against the sides of its last
   conflict and what stood there before the repair. It
   refuses any other change there.
6. It repairs everything and leaves no work out. Where an item's meaning would change, two works contradict each other or
   a work may have to be dropped, it asks the architect, with options and advice, and goes on with the rest meanwhile. It
   may hand in what is done, or the first of the merges asked for, beside an open question. Gather takes them, and the
   check waits until the mender has acted on the answer. A work leaves an open batch only as the architect or the owner holds or
   cancels it.
7. After four failed checks in a row it tells the architect what is stuck and how it means to go on before it may hand
   in another mend. Merging what conflicts does not count.
8. For a failure a repeat does not show, it hands in `check_again` once `run_tests` has run each thing that failed on the same commit and it passed. What `run_tests` cannot run, as a hosted
   workflow beside the machine or a unit that did not build, is marked so and needs no pass. Each
   failing check or test gets that once. The second time it must be mended.

### B4 Review

It is another session, new for each batch, at least at B3's level, and it reads the branch itself, as B3 does. Is
anything lost that either side of a merge meant; was a statement, a definition, a test or a rule weakened; does each
repair mend the cause; does each work still do what its item asks. Where much of a work changed, it judges the work
against the item's conditions. After a later mend it judges only what came since. B3 may answer a point in their
dialogue alone if the branch still has the checked tip.
A changed tip must come back as a mend for assembly, checking and review. A conflict or failed check
always needs a fresh mend, even if an earlier one is on record. The driver discards a rejected mend before asking
for a correction. A later answer in the dialogue cannot put it back.
Where they still disagree after two exchanges, B4 asks the architect, with each side as an option. The answer decides.

### B5 Land

1. Every question about a single work was settled before the batch took it. In one step of the store it looks only that
   main has not moved and that no work was held or cancelled since `assembled`, and records in all of them that the
   landing is under way. Where one does not hold, none is recorded, and B1 brings the branch up to date. The reservation
   covers every member and the batch item together. Until it is settled the driver refuses a message that holds a merge,
   a hold, reopening a dependency, marking a member merged by hand, or cancelling a member or the batch item.
2. It publishes the result on the commit, in a form that names, for each check, the machine or the hosted run that
   passed. The workflows of a push to main read it and do not run again; until a project's scripts read this form, they
   run.
3. It moves main to the branch's tip by one push that holds only where main is still the commit the branch holds. GitHub
   then marks each work's pull request merged by itself. The attempt and what
   became of it are recorded, and each outcome has one way on:
   - It landed. Each work ends as merged once. The timing history counts one whole check on the landed tip,
     even when a final mend follows the works. A restart reconstructs the same count.
   - Main had moved: the records of 1 are taken back, and B1 merges the new main into the branch.
   - It, or the publishing before it, was refused with main unmoved: the records of 1 are taken back, and the item says the refusal and waits. It
     tries again once someone lets it on.
4. After a restart, or an answer that never came, it reads main's history. The tip is there: it landed. It is
   not, and main is still where it was: it goes on from 2 where the records of 1 stand, and else goes on
   waiting. Otherwise main had moved. If Git cannot read the history, the reservation stands until a
   later read settles it. A push can have landed even when a later commit now heads main.
5. The engine asks the command to promote a passing machine build as described above. If that fails, the batch item says
   so and Gather tries once more. If the batch ran entirely hosted, the project is responsible for bringing main's build up to date.

## What the page shows

A waiting work says "waits in mq, 5 before it" or "in batch 12, being mended", and is green only once on main. The batch
item shows the batch open, its works, what failed and what was mended, and the batches before. The
System view counts each work landed, as now, and the time from the last review to main.

## What it can carry

The machine answers one item, the batch's mender, and runs that item's whole check. It once answered every work. On
2026-12-30 40 works asked at once, six at a time: the processors were full (a load of 110 to 120 on 32 threads), 22 of
the first 31 requests stopped at their limit, and half waited 9 minutes or more. So every work's own checks run on
GitHub, where the time of one does not hold back another.

## Moving over

1. Install the joined engineer and batch flows. Prepare the workflows, manifest reader and App as in
   [Using the merge queue](installing.md#using-the-merge-queue). Direct and machine whole checks
   are separate choices. They can be installed before switching.
2. Add and open the project's batch item and enable `pull_request.batches` on main. Once both are present,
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
merge and from the last review to main; checks and dollars for each work; works landed and withdrawn by batch, and why;
what the check of each work alone found and what only the batch found; what B4 found.
