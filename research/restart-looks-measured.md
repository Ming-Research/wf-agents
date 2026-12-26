# Why the items page did not answer after a restart

Measured on 2026-12-26 on the owner's machine, git 2.56.1. For the work that makes the items page answer soon after a
restart; delete it when nothing cites it.

## What happened

The engine's records, launch 72 (0d19b6bf9b, started 09:46 UTC): `/api/v1/items` answered no request for about 8
minutes; the longest then took 498 s. After the three launches before it (69 to 71) the longest first answers took
29 s, 55 s and 46 s.

## The cause

The repository of the project with the most works (31379 commits on main, 907 kept heads) had about 401000 loose
objects, and its commit-graph was last written on 2026-10-24. A walk over the commits of the last two months opens
each as a loose object. One head, 47cb82e1d9, warm cache:

| command | as the repository was | with a full commit-graph |
|---|---|---|
| `git rev-list --topo-order --ancestry-path --parents H..main` | 1.02 s | 0.02 s |
| `git merge-base --is-ancestor H main` | 0.62 s | 0.01 s |
| `git rev-list --count main` | 1.02 s | 0.01 s |

The command used before #2129, `git rev-list --first-parent --parents main ^H`, took 0.02 to 0.03 s: it does not walk
main's side branches, and it cannot say what main held before the head landed.

The full graph was written into a bare repository that borrows the objects (`objects/info/alternates`), so the owner's
repository was not changed: `git commit-graph write --reachable` with main alone took 1.02 s. The listing of the first
command was the same bytes with and without it.

The write the engine would run, over every reference: in a second bare repository with the same objects and a copy of
all 5695 references, `git commit-graph write --reachable --split` took 2.98 s, and the first command then 0.04 s.

## A sample of the whole look

Every 25th kept head (36 heads), one after another from a shell script: the listing, the walk to main before the
landing, `merge-base --all`, `diff --numstat`. 34.2 s as the repository was, 4.7 s with the full graph. Each head's
`merge-base --all` answer was the same both ways.

Not measured: the engine's own restart with the change. The overseer measures it at the next install.
