# `git worktree list` fails beside a lock being removed

For #1739. Measurements of 2026-12-22, git 2.56.1 on macOS, in a temporary repository with four linked worktrees.

## Cause, from git's source (tag v2.56.1)

`worktree_lock_reason` (`worktree.c`) looks whether `.git/worktrees/<id>/locked` is there and then reads it. It exits
with `failed to read '.git/worktrees/<id>/locked'` where the file went away in between. `git worktree list` calls it
for every worktree. `add`, `remove`, `unlock` and `move` call it only for the worktree they act on. `prune` only looks
whether the file is there.

In CI, the test `works_that_start_together_each_get_a_whole_worktree` met this on commit 329b3c40
(run 51095746726, observations O5789 and O5790).

## Reproduced

A loop wrote and removed the four `locked` files (the file operations of `git worktree lock` and `unlock`) while
`git worktree list --porcelain -z` ran 1,500 times. 35 runs failed with the message above. With `git worktree lock` and
`unlock` themselves as the writer, which writes far less often, 0 of 600 runs failed.

The state a reader meets (the file is there to a look and gone to a read) is made without a race by a symbolic link to
nothing: `ln -s nowhere .git/worktrees/w1/locked`. Then:

| command, on another worktree | exit |
| --- | --- |
| `git worktree add --no-checkout --lock` | 0 |
| `git reset --hard` in that worktree | 0 |
| `git worktree unlock` | 0 |
| `git worktree remove --force` | 0 |
| `git worktree prune` | 0 |
| `git worktree list --porcelain` | 128, the message above |

## The other window

`git worktree add` makes `.git/worktrees/<id>` and then writes `locked` and `gitdir`. A `git worktree prune` in between
removes the entry: an empty directory made by hand under `.git/worktrees` is removed by `prune` with
`gitdir file does not exist`. When this was measured, the engine ran its adds and prunes holding the project's
repository lock, except those of a fork of an ended work (the checkout that stands in for the worktree, and its
removal). The change for #1739 holds the lock there too. This window was not met in a run.
