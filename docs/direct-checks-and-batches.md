# Direct checks and batches

How an agent's small checks are answered in seconds by a machine the engine reaches over ssh, and how finished works
are merged many at a time by an item that mends what they break together. None of it is built yet; each part says when
it is.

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
2. A request has a name made of the work, the commit and what is asked. The command runs apart from the connection and
   keeps its result under that name. Where the connection breaks or the engine restarts, the engine asks by the name and
   gets the run still going or its result; it starts nothing twice. A build of 20 minutes thus outlives a restart.
3. The command writes one JUnit document in the form of the hosted workflow (`crates/carry/src/host/github/results.rs`),
   so the engine reads both alike.
4. A direct request stops at 5 minutes, and the result names the file that was being built. Of 417 such builds of
   proofs, half took 6 seconds or less, 72% took 10 or less and 90% took 38 or less.
5. The result says how many files above the change were not built.

### Directories

1. Each work has a directory, begun as a copy of main's build that shares its blocks, and removed when the work ends.
   One is about 8 GB as counted, of which only what the work changes takes new room.
2. A build sees its directory at the same path whichever work it is; the caches of rustc are void at another path
   (`docs/fast-checks.md`, principle 2). The sandbox gives it that path.
3. Main's build is the build of the last batch that landed, put in its place by one rename. Nothing builds main again.
4. Every night main is built from nothing and compared: a cache that says green for a red file is found there.

### The reach check

1. It is a cell of the engineer's flow between writing and the reviews. It runs before the first review, and again
   before the work enters `mq` where the change moved since. Between two rounds of a review only direct checks run.
2. A failure goes to the engineer with every error at once. No agent can ask for the check.
3. It took 108 seconds at the median, and up to 20 minutes where a low definition changed, with other builds beside it.
4. Where both its places on the machine are taken, it goes to the hosted workflow at once. Hosted machines are many and
   slower, and a slow reach check holds back one work alone.

### When the machine is away

A request that cannot reach it goes to the hosted workflow, which the engine says once, and the machine is tried again
after a minute. A whole check goes hosted too. The hosted workflows and their kept builds therefore stay.

### Rust

`docs/fast-checks.md` holds. A direct request builds the crate of the named test and nothing above it; lint and the
crates above are the reach check's. A crate too large to be compiled again in 10 seconds is split; a setting is changed
only where a measurement shows that it is enough.

## Part 2. The queue `mq` and its batches

### From writing to waiting

1. A work branches from main, never from `mq`, which may be red. The reach check and the reviews judge the work's branch
   alone.
2. While it is written, main's moves are not told to it. It takes main in where it needs something main has now, or
   where it is sent back for a conflict or by a batch. The engine's look at whether the work merges, made today at each
   move of main, is made only on entering `mq`.
3. Once the reviews pass, the engine tries the merge:
   - It merges: the work waits in `mq`.
   - It conflicts with main: it goes back to its engineer, once. The reviewers look only at what the resolving changed.
     The next time the work enters as in the next case.
   - It conflicts with works in `mq` alone: it stands in the queue unmerged, and the batch's mender resolves it.
4. A waiting work holds no slot of its project. Works that depend on it wait until it is on main.
5. What reaches a waiting work: a hold, a cancel or the owner's word takes it out of `mq` at once. In a frozen batch it
   is taken out at the next step of the batch, unless main has already moved. An agent's message waits for the landing.

### The item and its flow

Each project may have one item on the flow `batch`, a root beside the architect's, at the level the installation gives
such roots. It takes no slot, never ends and is kept by no architect. A project has at most one item of each flow that
says `root = true`; today it has at most one such item (decision a-project-has-one-root), which this changes. Its order
is B1 to B5, and a batch is one passage.

| Cell | Who | Runs when | Does | Writes |
|---|---|---|---|---|
| B1 Gather | engine | a work waits and no batch is open | freezes `mq` as the batch's branch, at most 12 works by the project's order, and begins a new `mq` from main | the works, their commits, the conflicts |
| B2 Check | engine | the batch's branch is new | runs the whole check on its head | passed, or every failure |
| B3 Mend | agent | conflicts, failures, or a point of B4 | resolves and mends; may leave a work out | commits, what it changed and why, works left out |
| B4 Review | agent | B3 wrote | judges B3's commits alone | yes, or its points |
| B5 Land | engine | B2 and B4 passed on one commit | moves main there and ends the works as merged | main's new head |

Where nothing conflicts and nothing fails, B3 and B4 do not run and no agent is paid for.

### B1 Gather

1. Each work becomes one commit on main's side, as in a lot today: its title, its item and its pull request. History
   shows each work apart from the others.
2. Works put first by hand go first, then the project's order. The rest wait for the next batch.
3. No timer holds a batch back for more works: works gather by themselves while a batch is mended.

### B2 Check

1. The project's declaration says which checks of the whole run on the machine; the others start hosted at the same
   time, and only where the batch touches their paths, as now. For Whitefoot the proofs run on the machine, since every
   waiting work waits for them and a batch builds them several times: hosted they took 57 minutes at the median, there 2
   to 20. The compiler's checks, Windows, macOS and the sanitizers run hosted.
2. It reports everything that failed. A failed test runs once more on the same commit, and once on main where it fails
   again; a red main holds is not the batch's.
3. After a mend, only what the mend reaches is built again. The files that passed are kept.

### B3 Mend

1. A new session for each batch, which goes on until the batch lands. It knows nothing of earlier batches.
2. It is given a list: for each work its item's title, its description of the change and the files it changed. It reads
   the background, the plan and the diff of those in a conflict or a failure through the tools; twelve plans whole would
   fill its context.
3. It has direct checks, on the batch's branch.
4. It may not change a statement to be proved, a test's expectation or a protected file to make a check pass.
5. **Leaving a work out.** It leaves a work out where the mending would change what the item asks, where the work
   contradicts main or another work, or where two rounds did not mend it. The works that use what it brought go too; the
   engine works them out by trying the merges without it. Where two works contradict each other, it leaves out the later
   one in the project's order. B1 then makes the branch again from the rest.
6. A work left out goes back to its engineer with the reason, takes main in and comes again. The architect is told, and
   decides whether the item changes. One left out twice waits for the architect.
7. After four rounds with no green the engine lands none of it: it splits the batch in two and begins with the first
   half. A batch of one that fails so goes back to its engineer.

### B4 Review

It is another session than B3's, at least at its level. It reads B3's commits and the works they touch: was a statement,
a definition, a test or a rule weakened; does each work still do what its item asks; is each conflict resolved for both
sides. Its points go to B3. After two exchanges without agreement the work in question is left out.

### B5 Land

1. Main moves only from the head the batch began from. Where main moved by another hand, the batch takes the new main in
   and B2 runs again.
2. One push lands every commit of the batch, and the works end as merged together. The check is recorded on the commit, so
   that no workflow of a push to main repeats it.
3. The engine makes the new `mq` again from the new main and merges the works that came meanwhile. This builds nothing.
4. The machine's build of the batch becomes main's build.

### When something stops

| What | Then |
|---|---|
| The engine restarts | it goes on from the records: the frozen branch, the works, the results by name |
| The machine is away | the whole check runs hosted; a running one is asked for again by its name |
| B3's round fails or its account is spent | as any agent's round: tried again, or moved to another account |
| The batch cannot go on | the item waits and says why; `mq` goes on taking works |
| The item is on hold or closed | works gather in `mq` and none lands |

## What the page shows

A waiting work says "waits in mq, 5 before it" or "in batch 12, being mended", and is green only once on main. The batch
item shows the batch open, its works, what failed, what was mended and who was left out, and the batches before. The
System view counts each work landed, as now, and the time from the last review to main.

## What it can carry

One work asked for 89 direct builds in two hours, 17 seconds each at the mean and mostly on a few threads, so direct
checks alone should carry 20 to 30 works being written (worked out, not measured). What fills the machine is the reach
and whole checks: five works being written, with whole builds and other measurements beside them, kept 15 to 19 of the 32
threads busy. Those checks give way to the direct ones by weight, and a reach check that waits goes hosted. A project's
slots are raised by the wait of direct requests as measured: while nine in ten begin within 2 seconds there is room. A
second machine is one more line of the settings.

## Moving over

1. Direct checks for Whitefoot's proofs, then the reach check, then Rust in both projects. Works under way go on: a cell
   already passed is not run again.
2. The flow `batch`, beside the present merging. A project with a batch item merges by it alone; one without, as before.
   Works already in the present queue finish there first.
3. Once ten batches have landed in both projects: the lot's search, the early runs, the checks before a work's turn, the
   rule that a work leads after ten conflicts and the checks a pull request starts are removed from the engine.

## How it is judged

For works of like size, against the figures in "Why": seconds from a direct request to its answer; hours from start to
merge and from the last review to main; checks and dollars for each work; works landed and left out by batch, and why;
what the reach check found and what only the batch found; what B4 found. If over a quarter of the works entering `mq`
conflict with main, taking main in before the reviews is weighed again.
