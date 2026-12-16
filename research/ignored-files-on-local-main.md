# Ignored files when local main moves

Item #1450. This record serves the tests and review of updates to local main. Remove it when those tests and the
Git versions the engine supports no longer need this record of the command's behaviour.

## Where the engine moves the checkout

On the base of this work (`53431087eede05411d2a84abbac55b63921b90da`), `follow_main` in
`crates/carry/src/git.rs` advances a checked-out local main after a GitHub fetch. `git::merge` advances it to one
checked commit. `Local::land` in `crates/carry/src/host/local.rs` advances it to the last checked commit of a lot of
works. All three use `git merge --ff-only --quiet`. A local main without a checkout follows a fetch by reference.

`fit_checkout` reads `git status --porcelain --untracked-files=no`. Its report is about tracked changes. The merge
command handles collisions with files outside the index. Where `follow_main` leaves the checkout, `GitHub::main`
keeps the fetched head as its answer and records the reason in the engine log. In the local host the reason goes
back through the merge act.

## What Git did on December 16, 2026

The probe used Git 2.54.0 (Apple Git-157), the `SAFE` arguments from `crates/carry_base/src/programs.rs` and fresh
repositories. In each repository an incoming commit added a path. After switching back to `main`, the probe wrote
different bytes at the path to protect and put that path or its parent directory in `.git/info/exclude`.
`git check-ignore` found the file, tracked status was empty, and `git rev-parse --quiet --verify MERGE_HEAD` exited 1.
The probe compared the command's exit status and stderr, main's commit, tracked status, `MERGE_HEAD` and file bytes.
It did not use the owner's checkout or data. W1439 recorded the same-path fast-forward case in
`3720f05d2ab1ea53e4c382033d0339e23e5dfcea`.

| Incoming path | Ignored file | `merge --ff-only --quiet` | With `--no-overwrite-ignore` |
| --- | --- | --- | --- |
| `mine` | `mine` | Exit 0, main moved, file overwritten | Exit 1, main and file kept, Git named `mine` |
| `mine/child` | `mine` | Exit 0, main moved, file replaced by a directory | Exit 1, main and file kept, Git named `mine` |
| `mine` | `mine/child` | Exit 0, main moved, directory replaced by a file | Exit 1, main and file kept, Git named `mine` |
| `other` | `mine` | Exit 0, main moved, ignored file kept | Exit 0, main moved, ignored file kept |

The fast-forward moved main to the incoming commit itself on every success. Where it refused, it left no merge in
progress and no tracked change. Its explicit `--no-overwrite-ignore` also refused the same-path collision with
`branch.main.mergeOptions` set to `--overwrite-ignore`.

The command used by `merge_branch` for flows with no check, `git merge --no-ff -m <message> <incoming>`, behaved
differently in the same-path case. It exited 0 and overwrote the file with and without `--no-overwrite-ignore`. This
is a separate defect from advancing main to a checked commit or a fetched head.

## What the engine did in CI

[Fast run 49809584649](https://github.com/Ming-Research/wf-agents/actions/runs/49809584649) ran the regression tests
on `f2e1c4a45e58c1c27d1ed7685a4ee260b719f388`. The three tests called the engine against real Git repositories.
Each failed with exit 101 at the first assertion, which checks the ignored file's bytes. Following a fetched head
changed `Mine.` to `Sunny.`, landing a checked commit changed it to `Bye.`, and landing a checked lot changed it
to `Two.`. The control that followed a fetched head while keeping an ignored file at a different path passed.
