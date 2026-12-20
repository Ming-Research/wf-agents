# A work's worktree whose checkout was cut, and taken as made

Question: why did the first round of Whitefoot #1559 fail with `design/constitution.md cannot be read in the work's
worktree: No such file or directory`, when the file is on Whitefoot's main?

## What the records and the machine show (read on 2026-12-20)

- The worktree of W1559 holds 570 of the 10,166 files of its commit. Its index is empty (every file shows as staged
  deleted). The checkout stopped in the middle of `archive/research/minimal-systems-capability/privileged-basis/`: the
  last file written, `DENSE-CONTEXT-ROUTE-OBLIGATION.tsv` (27 MB in the commit), is 0 bytes, and the next file in the
  tree's order is absent. `design/` comes after `archive/` in that order, so it is not there.
- Git's own directory for the worktree still holds `locked` with the text `initializing` and an empty `index.lock`.
  Git writes `locked` before it checks the files out and takes it away when the checkout ends; it takes it away on an
  error too, but not when the program is killed.
- The same two markers are on W1096's worktree (Whitefoot, 2026-12-19). No other worktree of the engine's has them.
- W1559's first round of the cell `S1` (the act `start`) ended `failed` at 10:21:12.3 UTC, 55 s after the work was let
  run at 10:20:17.5; git's own log for the worktree has its first entry at 10:21:11. W1560, started at the same
  moment, failed at 10:21:12.9, 55 s after. Both retried 10 s later; W1559's retry came back in 10 ms, W1560's made
  its worktree whole in about 4 s.
- All 22 failed rounds of `S1` in the records are Whitefoot's; `wf-agents` has 491 rounds of `S1` that came back and
  none that failed. The records also hold 85 pauses (54 works) of the words "cannot be read in the work's worktree";
  most name `docs/constitution.md` and are of the 2026-11-25 import, which this research did not explain. W1431 (wf-agents, 2026-12-19) and W1529 (Whitefoot, 2026-12-20) had a fork fail on
  `Unable to create '.../worktrees/<work>/index.lock': File exists`, the same left-over.

## What the code does

- A round of an engine act is stopped at the line of its cell's history (`act_limit`, decision
  an-act-round-that-waits-for-no-ci-run-is-stopped-at-the-line-of-its-cells-history). Its clock leaves out only the wait
  for its lot, so the wait for the project's repository lock counts. A start of a Whitefoot work that got the lock late
  was stopped a second into `git worktree add`, which killed git.
- The next try of `start` (`git::start`, and `git::place_on_main` for a work that follows main) takes a directory that
  is there as made when its `HEAD` names the work's branch. The fork's stand-in worktree (`agents.rs`) takes any
  directory there as made.

## Reproduction (git 2.56.1, scratch repository, not the engine)

A `worktree add` whose smudge filter waits, killed once the filter began: the directory held only `.git`; the
admin directory held `locked` = `initializing` and `index.lock`; `git worktree list --porcelain` said `locked
initializing`; the worktree's index was empty. `git worktree add <dir> <branch>` then refused (`already exists`),
`git worktree remove --force` refused (`cannot remove a locked working tree`), and `git worktree remove --force --force`
took it away.

A cut at the other end of git's `add`, after the registration and its `locked` file are written and before the
directory is: the registration stays locked as `initializing` with no directory. `git worktree list --porcelain` shows
it (`locked initializing`), `git worktree add <dir> <branch>` refuses for good (`is a missing but locked worktree`),
`git worktree prune` keeps it, and `git worktree remove --force --force <dir>` clears it. (Made by moving a finished
worktree's directory away and writing `locked`; not by a real kill, whose window is microseconds.) A SIGTERM instead of
the kill made git remove its own half-made worktree.

## What is not known

The failure text of W1559's first round is not in the records (the store keeps it hidden from queries) or in the
engine's log, so that the act's limit was what stopped it is read from the 55 s both works took and from the first
entry of git's log, one second before; the limit's own number for that round was not seen.

## The lock reason is translated

Git writes the reason with `write_file(sb.buf, _("initializing"))` (`builtin/worktree.c`, `add_worktree`), so it is in
the language of the locale the `worktree add` ran in. Run with `LC_ALL=zh_CN.UTF-8 LANGUAGE=zh_CN` and with
`LC_ALL=de_DE.UTF-8 LANGUAGE=de` and killed during the checkout (git 2.56.1 from Homebrew, scratch repository), the
`locked` file held `初始化` and `initialisiere`. The engine's git keeps `LANG` and every `LC_*` of the engine's
environment (`carry_base/src/programs.rs`, `kept`), so the reason is English only where the engine runs in an English
locale. The worktrees of #1559 and #1096 hold `initializing`, as git writes it in an English or unset locale; the engine's own environment was not read.
