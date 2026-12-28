# Processor time of agents' git searches

Question: what filled the processor of the machine the agents run on, and what bounds it. Read on 2026-12-28 on that
machine (10 cores: 4 performance, 6 efficiency; macOS; git 2.56.1), in the Whitefoot repository: 6,714 refs, 1,095
`work-*` branches, `proof/` about 58 MB in a worktree.

## Agents' commands, 09:50 to 10:30 UTC

From the agents' session transcripts: the time from a shell command's call to its result (clock time, not processor
time), summed over commands that ran side by side.

| Commands | Count | Seconds |
| --- | --- | --- |
| Without git | 1,576 | 1,938 |
| With git | about 760 | about 1,700 |
| of those, a loop over commands, or one that names all refs, with git | about 110 | about 800 |

Three commands that ran git once per branch, or over every branch, started within 21 s of one another at 10:16 and each
took about 120 s, the command's time limit.

The engine's own process used 294 s of processor time in the 40 minutes from 09:50 (`load_samples`; the programs it
starts are not counted).

## One search, measured

`git grep -lE <pattern> <branch> -- proof`, once for each of the 20 latest `work-*` branches, one after another. The
machine was in use (load average about 5).

| `grep.threads` | Clock s | Processor s (user + sys) | Processor s a branch | Cores while it runs |
| --- | --- | --- | --- | --- |
| default | 4.8 | 25.4 | 1.27 | about 5.3 |
| 2 | 9.2 | 18.0 | 0.90 | about 2 |
| 1 | 20.0 | 18.6 | 0.93 | about 1 |

Over all 1,095 branches this is about 1,000 to 1,400 processor s, so such a loop reaches its time limit without an
answer.

One `git grep` naming the same 20 branches costs what the 20 calls do: 3.1 s of clock, 22.8 processor s. It searches
each ref's files anew, so what bounds the cost is the number of refs searched, not the number of commands.

One command over every ref's history, `git log --all --source -G<regex> -- proof`: 9.7 s of clock, 9.1 processor s.
`git log --all --source -S<text> -- proof`: 4.6 s of clock, 4.0 processor s, and it names
a ref for each commit found. `git for-each-ref --contains <commit>`: 0.04 s.

## Not measured

- How much of the processor time of the period these commands were: the system keeps no past per-process time.

## Priority the agents already run at

The engine runs as a launchd job whose plist sets no `ProcessType`; `launchctl print` gives `spawn type = daemon`, and
`man launchd.plist` says such a job gets "light resource limits". `ps -o ni,pri` gives niceness 0 and priority 20 for
a `claude` the engine started, and 31 for the owner's terminal shells. A command started from an agent's shell at
niceness 20 still shows priority 20, so raising niceness does not visibly lower the agents. `taskpolicy -b` gives
priority 4 from the same shell; it also keeps a program to the efficiency cores (Apple's documented background class,
not measured here).
