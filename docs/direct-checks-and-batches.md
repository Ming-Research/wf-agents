# Direct checks and batches

How an agent's small checks are answered in seconds by a machine the engine reaches over ssh, and how finished works
are merged many at a time by an item that mends what they break together. The engine can send direct and reach checks.
The shared limits for all three kinds and batches are still to come.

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
| Reach | the engine, before the first review and before entering `mq` | all that the change reaches | what the work broke elsewhere | the engineer |
| Whole | the engine, on a batch | every check a merge needs | what the works break together | the batch's mender |

## Part 1. Direct checks and the reach check

### What the engine does today

`run_tests` sends a request for named tests and checks directly when the installation gives an ssh name and a
slot count for the project, and main declares the executable. Projects sharing an ssh name share the slots.
Only one call per work can ask for a machine slot at a time. The machine takes waiting calls in arrival order.
The engine applies a new slot count and wakes waiters only when it accepts the settings. It records both waits
apart from the run. A measurement, a workflow named by hand or a request for a job log keeps the whole call
hosted. Checks before a merge stay hosted too.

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
3. Three kinds of request share the machine by weight, not by fixed threads: direct 100, reach 20, whole 10
   (`CPUWeight` of the scope each runs in). An idle machine gives all it has to whichever runs; a busy one serves direct
   requests first. At most 12 direct, 2 reach and 1 whole run at once; each has a limit of memory. The numbers are
   chosen, not measured, and are settings of the installation.
4. A request runs in a sandbox (`bwrap`): no network, no home directory, the toolchain and main's build read-only, and
   its own work's directory. Proofs and tests are programs an agent wrote (principle agent-writing-is-data), and one
   that could write another work's directory, main's build or a batch's could turn a red check green. The batch and
   main's build are written only by requests of kind whole.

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
   half took 6 seconds or less, 72% took 10 or less and 90% took 38 or less.
5. The result says how many files above the change were not built.

### Directories

1. Each work has a directory, begun as a copy of main's build that shares its blocks, and removed when the work ends.
   One is about 8 GB as counted, of which only what the work changes takes new room.
2. A build sees its directory at the same path whichever work it is; the caches of rustc are void at another path
   (`docs/fast-checks.md`, principle 2). The sandbox gives it that path.
3. Main's build is the build of the last batch that landed, put in its place by one rename. Nothing builds main again.
4. A build is taken as main's only from the batch's own directory, which no program of a work can write while it is
   judged. Every night main is built from nothing all the same, to find a fault of the caches themselves.

### The reach check

1. It is a cell of the engineer's flow between writing and the reviews. It runs before the first review, and again
   before the work enters `mq` where the change moved since. Between two rounds of a review only direct checks run.
2. A failure goes to the engineer with every error at once. No agent can ask for the check. An engineer hands the change
   in once the direct checks of it passed, or stopped at their limit with no error: the reach check then builds the rest.
3. It took 108 seconds at the median, and up to 20 minutes where a low definition changed, with other builds beside it.
4. Where both its places on the machine are taken, it goes to the hosted workflow at once. Hosted machines are many and
   slower, and a slow reach check holds back one work alone.

The [contract](fast-checks.md#the-reach-check) gives the declaration and the command. I4 runs before the first
code review. T6 is the second place, after the reviews and before the present merge steps. They share the versions
of `head` and `reach_declaration` dealt with by a finished run. The walk can tell from the records alone whether
it needs another run. The declaration is the fast table from main, including the hosted jobs and timeout. A change
to another table does not cost a run. A failure writes `reach_failed` for I1, which must commit a fix to run the
check again. Since main moves only after the whole check passes, the engine treats a failure as the work's
until shown otherwise, and three consecutive returns from the same cell bring a mistaken verdict to the owner.
When the check gives no verdict, the engine tries once more on the same head on GitHub. If that too gives
no verdict, it holds the work for the owner with both reasons.
A project without `ci.fast.reach` and a submission without a change skip both places.

The engine keeps separate counts for direct and reach checks on each ssh alias. It sends a reach check hosted
also when a direct request is waiting. The builder controls how much processor time and memory each command uses.

### When the machine is away

If the machine cannot be reached or the connection breaks before a result, the engine tries it again after
a minute. If a hosted runner is available the engine announces the switch once and saves the choice before dispatch.
After a restart it follows that same run. Once GitHub confirms that every run of the call was cancelled,
the engine can try the machine again. With no runner configured it holds the call without choosing a workflow.
A command that ran and failed gives a result and stays direct. A whole check goes hosted too.
The hosted workflows and their kept builds therefore stay.

### Rust

`docs/fast-checks.md` holds. A direct request builds the crate of the named test and nothing above it; lint and the
crates above are the reach check's. A setting is changed before a crate is split. Whitefoot's compiler, 490,000
lines in one crate, was built again after a change of one function in 13.4 to 14.1 seconds, and in 9.6 to 10.0 with
`lto = "off"`; the parallel front end took 12.3 to 13.7, and optimisation level 1 with `lto = "off"` 11.5 to 12.9.

## Part 2. The queue `mq` and its batches

### From writing to waiting

1. A work branches from main, never from `mq`, which may be red. The reach check and the reviews judge the work's branch
   alone.
2. While it is written, main's moves are not told to it. It takes main in as its first round of writing starts, where it
   needs something main has now, or where it is sent back for a conflict or by a batch. The merge of main asked of an
   engineer when the change is done, and the engine's look at each move of main (I2), are taken out; the forms of the
   design tree that I2 checks are checked with the reach check.
3. **Entering `mq`** is a cell of the engineer's flow in place of M3 to M7. It asks what the check before a merge asks
   today: the reviews passed on this head, the reach check passed on this commit and declaration, the protected and
   temporary files are answered for, no hold or question is open. Then the engine tries the merge:
   - It merges: the work waits in `mq`.
   - It conflicts with main: it goes back to its engineer, once. The reviewers look only at what the resolving changed.
     The next time the work enters as in the next case.
   - It conflicts with works in `mq` alone: it stands in the queue unmerged, and the batch's mender resolves it.
4. A waiting work holds no slot. Works that depend on it wait until it is on main. A work that ends without a change
   goes its own way, as today.
5. A hold, a cancel, the owner's word or a message that holds the merge takes a work out of the queue or of the open
   batch, until B5 has recorded that it lands. From then on a cancel is refused until it is known whether it landed. The last
   work taken out of a batch closes it.

### The item

Each project may have one item on the flow `batch`, at a root beside the architect's, at the level the installation
gives it. It never ends and takes no slot. A flow says what its root is for: `architect` or `batch`, and a project has at
most one root of each. Only the architect's root gives the project's order, keeps items and speaks as the architect. The
owner opens, closes and holds the batch item as any item.

### The records

`mq` and a batch's branch are made from records and are never the record themselves.

| Datum | Written by | Holds |
|---|---|---|
| `queue` | the driver, as a work enters or leaves | the waiting works in order, each with its head |
| `batch` | B1 | the batch's number, main's commit it begins from, its works in order, each with its head |
| `withdrawn` | the driver, as a work of the open batch is held, cancelled or called back | the works taken out, and why |
| `assembled` | B1 | the commit that has every work of the batch and every mend, or the first conflict in order |
| `whole` | B2 | each check the declaration lists, passed, failed or missing, for one `assembled` |
| `mend` | B3 | its commits, what each changes and why, the works it leaves out; or that it gives the batch up |
| `mend_talk` | B3 and B4 | their dialogue on the mends: B4's points, B3's answers |
| `mend_ok` | B4 | its verdict on every mend `assembled` holds |
| `closed` | B5 | what became of each work: on main, or back in the queue; and main's new head. It ends the batch |

A new version of `batch` or `assembled` makes void what was judged before it. The works of an open batch are kept apart
from the queue, so that new arrivals change nothing of it.

### The flow

| Cell | Who | Runs when | Does |
|---|---|---|---|
| B1 Gather | engine | `queue` holds a work and no batch is open; in an open batch, a new `mend` or `withdrawn`, or main moved by another hand | opens a batch of at most 12 works, or goes on with the open one; assembles its works and mends in order on main |
| B2 Check | engine | `assembled` holds every work | runs the whole check on it |
| B3 Mend | agent | `assembled` names a conflict, `whole` is not all passed, or `mend_talk` has a point of B4 | resolves, mends, answers, or leaves a work out |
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
3. Works put first by hand go first, then the project's order.
4. Where the batch is assembled again, a conflict resolved before is resolved the same way where the same two sides
   meet, and is otherwise given to B3 again. The mends are kept where the works are the same, and dropped where a work
   left, since they may hold a part of it; B3 makes anew what `whole` still needs.

### B2 Check

1. The project's declaration says which checks of the whole run on the machine; the others start hosted at the same
   time, and only where the batch touches their paths, as now. For Whitefoot the proofs run on the machine, since every
   waiting work waits for them and a batch builds them several times: hosted they took 57 minutes at the median, there 2
   to 20. The compiler's checks, Windows, macOS and the sanitizers run hosted.
2. It has passed when each check the declaration lists for these paths reported and passed. A check that is missing, was
   skipped without the declaration's leave, or ran on another commit has not passed.
3. It reports everything that failed. A failed test runs once more on the same commit; one that then passes is recorded
   as unsteady and does not stop the batch.
4. After a mend every check runs again, on the files built before; only what the mend reaches is built.
5. A failure main has too is mended by B3 as any other, so a red main never waits for a repair that waits behind it. A
   fault of the machine or of GitHub is no failure: the check waits and is tried again, and the item says so.

### B3 Mend

1. A new session for each batch, and none of an earlier one. It goes on until the batch lands.
2. It is given a list: for each work its item's title, its description of the change and the files it changed. It reads
   the background, the plan and the diff of those in a conflict or a failure through the tools; twelve plans whole would
   fill its context.
3. It has direct checks on the batch, in a directory apart from the one B2 judges in.
4. It may not change a statement to be proved, a test's expectation or a protected file to make a check pass. B5 looks at
   its files as the check before a merge does today, and lands none that needs an answer it does not have.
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
asks; is each conflict resolved for both sides. B3 may answer a point instead of mending it, in the dialogue the two share.
Where they still disagree after two exchanges, the work in question leaves the batch and waits for the architect, or the
owner where the architect's answers are off. That is not counted as left out. Whoever decides writes how the point is to
be settled, and the work goes to I1 with it and with B3's mend to read. No mend of one batch is carried into another.
A dispute that belongs to no work of the batch, as over a failure main had before, gives the batch up, and the same
person decides how that failure is mended.

### B5 Land

1. In one step of the store it looks once more that nothing was withdrawn since `assembled`, and at each work (its head
   the one checked, every file answered for), and records in all of them that the landing is under way. Where one does
   not hold, none is recorded: the driver writes that work into `withdrawn` with the reason, which runs B1, and the work
   goes to the cell of its engineer that the reason names.
2. It publishes the result on the commit, in a form that names, for each check, the machine or the hosted run that
   passed. The workflows of a push to main read it and do not run again; until a project's scripts read this form, they
   run.
3. It moves main by one push that holds only where main is still the commit the batch began from. The attempt and what
   became of it are recorded, and each outcome has one way on:
   - It landed: each work ends as merged, once.
   - Main had moved: the records of 1 are taken back, and B1 assembles the batch again on the new main.
   - It, or the publishing before it, was refused with main unmoved: the records of 1 are taken back, and the item says the refusal and waits. It
     tries again once someone lets it on.
4. After a restart, or an answer that never came, it reads main's history. The landings are there: it landed. They are
   not, and main is still where the batch began: it goes on from 2 where the records of 1 stand, and else goes on
   waiting. Otherwise main had moved.
5. The machine's build of the batch becomes main's build. Where the batch was checked hosted there is none, and main's
   build is brought up to date after the landing.

## What the page shows

A waiting work says "waits in mq, 5 before it" or "in batch 12, being mended", and is green only once on main. The batch
item shows the batch open, its works, what failed, what was mended and who was left out, and the batches before. The
System view counts each work landed, as now, and the time from the last review to main.

## What it can carry

This is not known yet. What is known: one work asked for 89 direct builds in two hours, 17 seconds each at the mean; five
works being written, with whole builds and other measurements beside them, kept 15 to 19 of the 32 threads busy; and in an
earlier measurement of eight loops the disk, not the processor, was the limit (`docs/fast-checks.md`). Before the slots of
a project are raised, direct, reach and whole checks are run together and their waits, processor time and writes read.
Slots go up while nine in ten direct requests begin within 2 seconds.

## Moving over

1. Direct checks for Whitefoot's proofs, then the reach check, then Rust in both projects. Works under way go on: a cell
   already passed is not run again.
2. The flow `batch`, with the engineer's flow that enters `mq`. A project turns from lots to batches at one moment: no new
   lot begins, the one open lands or fails, and the works still waiting enter `mq`. The two never merge at once.
3. Once ten batches have landed in both projects: the lot's search, the early runs, the checks before a work's turn, the
   rule that a work leads after ten conflicts and the checks a pull request starts are removed from the engine.

The decisions this changes: a-project-has-one-root, an-engineer-merges-main-only-where-it-must,
a-run-that-changes-the-code-takes-main-in, a-project-checks-and-merges-a-lot-at-a-time and those of the lot after it,
the-check-judges-the-commit-that-lands, a-red-the-change-did-not-make-is-not-sent-back,
a-cancel-meeting-a-merge-under-way-is-refused, tests-run-where-the-host-checks.

## How it is judged

For works of like size, against the figures in "Why": seconds from a direct request to its answer; hours from start to
merge and from the last review to main; checks and dollars for each work; works landed and left out by batch, and why;
what the reach check found and what only the batch found; what B4 found. If over a quarter of the works entering `mq`
conflict with main, taking main in before the reviews is weighed again.
