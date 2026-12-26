# Why a testing round's restore took main's files out of a branch, and which works it reached

For whoever changes how the engine reads main's part of a work's branch. Checked on 2026-12-25 (the machine's date) on
the engine's records and the projects' repositories.

## The fault (work W1891 of Whitefoot, run 218)

- The round was handed `ab9a3c358`: the merge of main at `ae5e99760` on the work's commit `1014beb2a`. The engine kept
  `1014beb2a` as the head the round began on. That is as designed: the work's head leaves out merges of main on top.
- The branch had also merged the branch of another work (`3e3fa4b76`) before it landed. Once main took it in too
  (`009da628b`), the branch held two commits of main, `3e3fa4b76` and `ae5e99760`, neither holding the other.
  `git merge-base --all <main> c381774b8` names both.
- The engine asks `git merge-base` without `--all` and got `3e3fa4b76` for the head the round began on and for the head
  it ended on. So it took the branch to have taken in no main during that span, compared `1014beb2a` with `c381774b8`,
  and named the 15 files that `ae5e99760` had brought as the round's change. The restore commit `6043fc19f` took them
  back.
- Confirmed by git on those commits: with the two merge bases merged into one commit first, and that merged with
  `1014beb2a`, the only file that differs from `c381774b8` is the round's test. The same holds comparing from
  `ab9a3c358` itself. The test `what_each_of_two_commits_of_main_brought_is_not_the_runs_change` shows the fault in a
  made repository (red in CI run 51917900327).

## The restores made before this was found

The engine's table `restores` holds 20 restores (19 of Whitefoot, 1 of wf-agents). One found nothing to take back.
The restore commits of the other 19 are all still reachable from a reference, merged works through main's history.

For each, each file the restore commit changed was compared with its content at the head the round began on, and, where
a merge of main lay on top of that head when the round started, with its content at that merge.

- Every restore gave each file the content of the head the round began on. So main's content could be lost only where a
  merge lay on top of it.
- Two had such a merge. The restore of work W1844 undid nothing the merge brought. The restore of work W1891
  (`6043fc19f`) undid all 15 files; the work has not merged, and its engineer put them back (`b893b0cd1`).

So no merged work lost content of main. No restore was left that could not be compared. A branch that was deleted does
not matter here: none of the 19 restore commits is missing.
