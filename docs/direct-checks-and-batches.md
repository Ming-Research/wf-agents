# Direct checks and batches

How an agent's small checks are answered in seconds by a machine the engine reaches over ssh, and how finished works
are merged many at a time by an item that mends what they break together. Nothing of this is built yet; each part says
so until it is.

## Why

Measured on 73 proof works of 1,500 to 5,000 lines merged from 25 to 30 December 2026: a work took 16.6 hours at the
median from its start to its merge (20 at the mean), of which its agents worked under 2. It asked for 29 checks at the
median, each answered after about 13 minutes at the mean, though the job itself took about 3.5. Merging took 6.2 hours
at the mean. One work of the same size done by hand on the build machine took 2.3 hours: it built 89 times, half of the
builds in 7 seconds or less, and merged in about 10 minutes.

So the time goes into waiting, and into merging again after other works merged first. Fewer checks alone save at most
the wait for checks, about 6 hours of the 20.

## Part 1. Direct checks

1. **What is asked.** `run_tests` stays the one tool. Where the installation names a machine for the project, a fast
   request goes to that machine. The full workflows, measurements and workflows named by hand stay where they are.
2. **How it gets there.** The engine pushes the commit over ssh to a repository on the machine and runs the project's
   declared command there in the same connection, kept open between requests. The command prints its results in the
   form the fast workflow writes, so the engine reads both alike. One request starts one push and one command: an
   opened connection answers in 0.05 seconds where a new one takes 0.5.
3. **What is built.** The files the commit changed since the work's last passing request, the names the agent gives,
   and what those need beneath them. What stands above them is not built: the result says how many files that leaves,
   and the check before the reviews builds them (6). Of 417 such builds of proofs, half took 6 seconds or less, 72%
   took 10 or less and 90% took 38 or less; bringing everything above up to date took 108 seconds at the median and
   up to 20 minutes.
4. **Where it is built.** Each work has a directory of its own on the machine, begun as a copy of main's build that
   shares its blocks, and taken away when the work ends. A build sees its directory at one path, whichever work it is
   (`docs/fast-checks.md`, principle 2).
5. **How many at once.** The installation says how many requests the machine answers at once. The next waits its turn,
   and the wait is recorded apart from the run.
6. **The check before the reviews.** Once the engineer hands the change in, the engine builds and tests on the machine
   everything the change reaches, once, before any review. A failure goes back to the engineer, who knows the change;
   the next time only what changed since is built. No agent can ask for it, so none runs it after each small change. It
   takes 1 to 3 minutes for most works and about 20 where a low definition changed. Two run at once at most, and with
   fewer threads than the direct requests, which go before them.
7. **When the machine is away.** A request that cannot reach it goes to the hosted workflow, and the engine says so
   once. The machine is tried again at the next request after a minute.
8. **What it may do.** The machine holds no credentials and nothing of the owner's. A command is stopped at its limit
   with everything it started.

## Part 2. Batches

1. **The item.** Each project may have one standing item on the flow `batch`, a root beside the architect's. The
   architect does not keep it. A project has at most one item of each flow that says `root = true`.
2. **What enters.** A work branches from main, never from `mq`, which may be red. Its engineer writes it on direct
   checks, and what it broke elsewhere is found by the check before the reviews and mended by the engineer (Part 1, 6).
   That check and the reviews judge the work's own branch, with nothing of `mq` in it. The whole tests run only on
   `mq`: what fails there is what the works break together.
3. **Entering `mq`.** Once the reviews passed, the engine tries the merge.
   - It merges: the work waits in `mq`.
   - It conflicts with main: it goes back to its engineer, who merges main, resolves the conflict and has the check
     before the reviews run again. The reviewers look only at what the resolving changed. A work goes back for this
     once; the next time B3 resolves it, so that no work chases main.
   - It conflicts only with works in `mq`: it stands in the queue unmerged, and B3 resolves it, having read both.

   Otherwise a work takes main in only where it needs what main just took, or where a batch left it out.
4. **The flow.** Each batch goes through these cells, and the next begins when it ends:

   | Cell | Who | What it does |
   |---|---|---|
   | B1 Gather | engine | Freezes `mq` as the batch's own branch, with every work in it, and begins a new `mq` from main for the works that come later. It names each work whose merge conflicts and leaves it to B3. |
   | B2 Check | engine | Runs every check a merge needs on the branch: on the machine what it can run, the rest hosted. It reports all failures at once. |
   | B3 Mend | agent | Resolves the conflicts and mends the failures. It may leave a work out, with the reason. |
   | B4 Review | agent | Reads only what B3 wrote: whether a statement, a definition, a test or a rule was weakened, and whether each work still does what its item asks. |
   | B5 Land | engine | Moves main to the commit B2 passed and no other, through one pull request, and ends the works in it as merged. It then makes `mq` anew from the new main and merges the waiting works into it again; one that conflicts now is treated as on entering. |

   B3 runs only where B1 or B2 found something, and B4 only where B3 wrote something. After B3 the walk goes back to
   B2, and it lands once B2 and B4 passed on the same commit.
5. **A new session for each batch.** The agent of B3 begins with nothing of earlier batches. It is given, for each work,
   the item's background, its plan and its description of the change, then the conflicts and failures.
6. **Leaving a work out.** B3 leaves out a work whose mending would change what the item asks, contradicts what main
   holds or another work of the batch, or did not succeed after two rounds. The works that use what it brought go with it. The batch is made again
   without them. The reason is written to the work, whose engineer goes on from it, and told to the architect, who
   decides whether the item changes.
7. **Main is not checked again** at the merge: its files are those B2 passed.
8. **`mq` never goes on from an earlier batch.** Nothing is tested on it before it is frozen, so making it anew costs a
   few merges, and a work left out leaves no trace in it. One batch is mended at a time; works that come meanwhile make
   the next one larger.
9. **After a stop of the engine** the batch goes on from its records: the branch, the works in it and the checks that
   passed.

## Part 3. Rust projects

`docs/fast-checks.md` says how a Rust project is arranged for fast checks, and those directories, one for each work, are
what Part 1 uses. The project's command chooses what to build from the names. A request builds the crate of the named
test and nothing above it; the lint and the crates above are the batch's.

## The order of building

1. Direct checks of Whitefoot's proofs, then of its compiler and of wf-agents.
2. The flow `batch`, first beside the present merging, by the works put on hold for it. The present merging of a project
   ends when its item lands its first batch.
3. The checks a pull request starts by itself, and the early runs of the present merging, are taken out.

## How it is judged

The same figures as in "Why", for works of like size: the time from a request to its answer, from start to merge, and
from the last review to the merge; the works a batch lands and leaves out; and what a batch's review found.
