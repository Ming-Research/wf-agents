# Works that start together write their worktrees one after another

Question: how long do works that start together wait for each other's checkout, and can git write a worktree's files
without the engine's repository lock while a cut checkout is still told apart?

## What the records show (read on 2026-12-22)

Time of each finished run of the cell `S1`, from the moment its run began to the moment it finished, works above W1500.
Runs that began within the same 2 s are one group. A run's time holds every round of it, failed rounds included.

| project | works in the group | groups | first done, mean | last done, mean |
|---|---|---|---|---|
| Whitefoot | 1 | 66 | 8.3 s | 8.3 s |
| Whitefoot | 4 | 5 | 7.6 s | 16.4 s |
| Whitefoot | 7 | 1 | 37.1 s | 75.5 s |
| Whitefoot | 8 | 1 | 11.3 s | 31.2 s |
| wf-agents | 1 | 15 | 2.0 s | 2.0 s |

In the group of 8, the four slowest took 22.2, 25.3, 28.5 and 31.2 s: about 3 s more for each place in the queue. The
group of 7 is the one of 2026-12-20 10:20 UTC, whose first rounds were cut
([worktree-cut-before-its-checkout-ended.md](worktree-cut-before-its-checkout-ended.md)). The records do not split a
run's time into the fetch, the registration and the writing of files. The shortest wf-agents run, 1.2 s, bounds a
fetch and a small checkout together.

## What git does (git 2.56.1, scratch repository of three files)

`GIT_TRACE=1 git worktree add -b w0 ../w0 main` starts `git branch w0 main` and then, with `GIT_DIR` and
`GIT_WORK_TREE` set to the new worktree, `git reset --hard --no-recurse-submodules`.

The same in three steps: `git worktree add --no-checkout --lock --reason initializing -b w1 ../w1 main`, then
`git -C ../w1 reset --hard --quiet --no-recurse-submodules`, then `git worktree unlock ../w1`. After the first step
`git worktree list --porcelain` says `locked initializing` and the directory holds no file; after the third the three
files are there, `git status` is empty and `HEAD` is on `w1`.

A `reset` killed while a smudge filter waits leaves the worktree `locked initializing` with part of the files and an
`index.lock`. `git worktree prune` keeps it, and `git worktree remove --force --force` takes it away.
