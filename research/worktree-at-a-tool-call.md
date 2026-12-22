# The worktree while a cell waits for a tool

For the maintainers of the round carrier, #1439. Keep this with the choice of how to hand over a worktree.

Can the next writer reply or commit everything in its checkout, while the writer waiting for a tool keeps
its exact edits and unfinished merge? Compare saving the first checkout's files and Git state and restoring
them in place with leaving it in a linked worktree and using a clean linked worktree for the next writer.
Use the same small Git history and file contents for both. Use a shared checkout as the control.

Reject a handover if the second writer can include a waiting edit with an ordinary commit of all files,
if a reply needs the first writer to finish, or if the first writer loses a file, an index stage, a merge
parent or a commit. Compare the saved index entries and file bytes, including a file with different staged
and unstaged bytes. Inspect a new writer's commit against its starting commit. Try a reply, a disjoint
change and a change to the same line. After the second writer advances the tip, check what Git can carry
forward without a decision and what must remain separate. A conflict has to stay visible to the writer
who can resolve it. Reopen the repository at the handover boundaries with no memory of the prior process.
These are checks of Git behaviour, with no timing comparison.

## What the probes did

I used Git 2.54.0 (Apple Git-157) in temporary repositories. The base had `edit`, `other` and
`collision`, each holding `base`, and ignored `cache`. Two branches changed `collision` to `ours`
and `theirs`. The first writer checked out the work branch at `ours`. In the merge cases it first
merged `theirs` and left the conflict open. In every case it wrote `staged` to `edit`, added it,
wrote `unstaged` over it and left `new` untracked and `cache` ignored.

I compared the commit id, `git ls-files --stage -z`, the file bytes and the contents and presence of
`MERGE_HEAD`, `MERGE_MSG`, `MERGE_MODE`, `ORIG_HEAD` and `AUTO_MERGE`. The second writer either did
nothing or wrote `visitor` to one file and ran `git add --all` and `git commit`. The table gives the
paths that differed between the starting commit and that commit. For a reply it gives whether Git
reported tracked changes or a merge. Each row started again in a fresh repository.

| Where the second writer worked | First writer | Reply | Wrote `other` | Wrote `edit` | First writer intact before any fast-forward |
| --- | --- | --- | --- | --- | --- |
| Same checkout | Partial stage | Dirty | edit, new, other | edit, new | Only for a reply |
| Same checkout | Conflict | Dirty | collision, edit, new, other | collision, edit, new | Only for a reply |
| Saved and restored | Partial stage | Clean | other | edit | Yes |
| Saved and restored | Conflict | Clean | other | edit | Yes |
| Linked checkout | Partial stage | Clean | other | edit | Yes |
| Linked checkout | Conflict | Clean | other | edit | Yes |

* For the save, I moved the files except `.git` and the worktree's private Git directory entries
  except `gitdir`, `commondir` and `HEAD` into two empty directories. I filled the empty checkout with
  `git read-tree --reset -u` at the saved id. To restore, I pointed its HEAD at a local branch at that
  id, moved the second writer's files and private entries aside by the same rule and moved back the
  first writer's. This exercises the sample layout only. It needs both directories throughout the
  moves and a way to distinguish every partial move. A stash cannot stand in for this save.
  `git stash push -u` exited 1 with the conflict and left the compared state unchanged.
* For the linked checkout, I made a local branch at the first writer's tip and used `git symbolic-ref`
  to point its HEAD there. I used `git worktree add` to check out the work branch in a fresh directory.
  The first writer stayed in its original directory. No private Git files needed moving or interpreting.
* In the shared checkout, replacing the unstaged bytes in `edit` left the full porcelain status unchanged
  (`MM edit` and `?? new`). A comparison of those lines would miss the second edit.

## Bringing the commits together

After both kinds of isolation I tried `git merge --ff-only work` in the first checkout. With a partial
stage and a change to `other` it exited 0 and kept both versions of `edit`. With a change to `edit`
it exited 1 and wrote `ORIG_HEAD` even though the tip, index and files did not change. With the first
merge still open it exited 128 for either change. In a separate trial the second writer added the
ignored path `cache` by force. A fast-forward exited 0 and overwrote the ignored file. Adding
`--no-overwrite-ignore` made it exit 1 and keep the file.

I also repeated that collision on a clean checkout of `main` with the Git settings of
`crates/carry_base/src/programs.rs`. Tracked status was empty and looking up `MERGE_HEAD` exited 1.
The command used in `follow_main` in `crates/carry/src/git.rs`, `git merge --ff-only --quiet` with
the incoming id, exited 0 and changed `cache` from `local` to `incoming`. With the same setup and
`--no-overwrite-ignore` it exited 1 and left `local`. This trial ran the Git command alone.

I repeated the linked cases with each Git command in a new process. I retried the handover by looking
for the saved branch at the original id, checking the symbolic HEAD, then looking for the new checkout.
For a reply the original checkout could take the work branch back with no change in the compared state.
For a commit I first finished the old merge where present, committed the staged version, then committed
the unstaged version in the original checkout. The other tip was then outside its history. Merging that
tip there succeeded for `other` and produced a conflict for `edit`. Its three stages held `base`,
`unstaged` and `visitor`. I resolved it there and committed.

I checked ancestry before returning the work branch to the first checkout. I detached the second
checkout at its tip with `git update-ref --no-deref HEAD`, advanced the work reference only from that
expected tip, and pointed the first checkout's HEAD back at the work branch. I retried from the refs
after each step, including after completion. The first checkout kept its files and index throughout
that transfer and the resulting branch contained both histories. A detached HEAD needs a distinct case
on retry. A plain `git symbolic-ref HEAD` failed there and the quiet form returned 1.

These probes cover stops between complete Git commands. They do not show recovery inside a command,
replay by the engine, or what an agent would infer about a pending merge. Prefer the linked checkout.
It keeps the only copy of unfinished work in place and lets Git own the layout. Either approach needs
to tell the first writer when another commit must be brought in.

## When to move the first checkout off the work branch

Can the second writer make a reply without even changing which branch the first writer has checked
out? In a further exploratory probe I gave the second checkout a new local branch at the work tip.
The first checkout had a conflict and a file with different staged and unstaged contents. It stayed
on the work branch through the reply and removal of the second checkout. The original commit, raw
index, file and conflict bytes, `MERGE_HEAD` and `MERGE_MSG` matched. Deleting the reply branch with
`git branch -d` from main failed because main lacked its tip. After verifying the tip was already
on the work branch, deleting its ref with that expected id worked.

I then gave two linked checkouts their own branches from the same tip. Each added just its own
version of a new file. Before advancing the work branch I checked ancestry, made a branch at the
old tip and pointed the first checkout's HEAD there with `git symbolic-ref`. Updating the work ref
with the expected old id succeeded once. The second update with the same old id exited 128, leaving
the first advance and both local commits intact. The first checkout still matched the saved state.

What if a pending tool advances the original checkout before the second writer offers its commit?
Compare advancing from the id the second writer started on with advancing after taking in the tool's
commit. Reject the approach if it can move the original checkout back to the old id, accept a stale
update, or lose either commit. Check both ancestries and the files after joining the histories.

I committed `answer` in the second checkout and `a.lock` in a detached tool checkout from the same
id. The first checkout fast-forwarded to the tool commit. The second writer's commit still included
the starting id, but `git update-ref` with that expected id exited 128 and the tool commit was not
its ancestor (`git merge-base --is-ancestor` exited 1). The first checkout stayed on the work branch
at the tool commit. I merged the tool commit in the second checkout, pinned the first checkout at
the **tool commit**, and advanced the work ref from that id. Both commits were ancestors of the
result. The work branch held both files with the expected contents. The first checkout still held
only the tool's addition and both checkouts were clean.

This tests the order of Git operations in a temporary repository. It leaves the engine's locking
and recovery to test. Delaying the switch saves a switch and its reversal for a reply. It requires
the engine to check the current tip before pinning and to carry a new commit from a local branch to
the work branch wherever the engine or an agent can advance it.

## What the engine did

[CI run 49801610861](https://github.com/Ming-Research/wf-agents/actions/runs/49801610861) ran
the real carriers with a scripted agent and Git at `ce2f949939c2444a325ccee113183968c777ce0e`.
In `crates/carry/tests/all/real/uncommitted.rs` the build edited `greeting.txt` and asked for a
query. The two tests of the plan held the result at the loop's inbox until the plan had answered.

* The owner spoke to the plan. The plan wrote only its reply. It was sent back for an uncommitted
  change. The assertion that it needed no second round failed with exit code 101.
* The owner changed the answer to a question the plan had asked without waiting. The plan wrote
  `plan.txt`, added all files and committed. The engine accepted the return. The assertion comparing
  the work branch with its starting commit failed with exit code 101. Both `greeting.txt` and
  `plan.txt` had changed.
* With no other writer, the build was sent back only when it handed in its result. This control passed.

[CI run 49802434186](https://github.com/Ming-Research/wf-agents/actions/runs/49802434186) ran the
merge cases at `5423d4b86ac8de59e3cd6132b6ee266d005635c2`. The build left a merge with no tracked
change. Git could read the merge parent and listed no changed file. The assertion that the plan could
reply without a second round failed with exit code 101. The engine sent it back for the open merge.
The control in which the build had to finish or undo its own merge passed.

These are cases in the trial flow. They show what the engine allowed the script to do. They do not
establish that a live agent made such a commit because of a message from the owner.

## A return on a clean checkout and a request for lock files

[CI run 49808330889](https://github.com/Ming-Research/wf-agents/actions/runs/49808330889) ran five
tests at `65decdc8c21aa86685cb370f7abdce47dd850d17`. Two failed at the intended assertions with
exit code 101.

* The build committed both the protected guide and an expected value before asking for a query.
  The test verified both paths in the commit and a clean tracked status. The plan replied to owner
  words and was sent back for both missing explanations. The controls asking the build itself for
  each reason passed. A clean checkout of that tip alone cannot settle who owes the reasons.
* The lock step reported `03fc459f`. The test kept the exact request at the host boundary, made a new
  commit and passed the request to the local host. The check printed the new id `c0b63933` as its HEAD.
  The control with no intervening commit printed the id the lock step reported. Both commits in the
  failing case held the lock files, so checking their contents alone would have missed the fault.

## When to check the identity of a private commit

Can a writer remake a commit with the wrong identity and still advance the work reference by a
fast-forward? Compare checking before and after advancing. Reject an order if the corrected history
needs to discard a commit already on the work branch, retains the rejected identity anywhere outside
main, or changes the waiting checkout's tip or files during correction.

In two temporary repositories the work branch had one commit beyond main. The waiting checkout
had an unstaged edit. Another linked checkout committed a change with a different author on a
private branch. I checked author and committer on `main..<candidate>` and remade the commit there
with `git commit --amend --no-edit --reset-author`. Its tree stayed the same.

* Advancing the work branch before checking left the corrected tip outside the history needed for
  a fast-forward. The ancestry check exited 1. Merging the rejected commit back made the check
  of the whole range name the same wrong author again.
* Checking first left the waiting checkout on the work branch while the private commit was being
  corrected. The corrected candidate passed the identity and ancestry checks. Pinning the waiting
  checkout and advancing the work ref from the expected id succeeded. The waiting checkout kept its
  old tip and edit. The work branch contained no commit with the rejected identity.

This checks Git history. The carrier still needs tests for sending back the bad return, keeping the
candidate private through a restart, withholding tool dispatch and accepting the corrected return.

## A recorded overlap and the words about the checkout

In W732 the implementation's run 19 asked for tests in call 20. The records `halted`, `done` and
`timed` put the request at entry 144, the result at 157 and the test on `5a6b4f2232`. Run 21
began while the call was open. Its cause was a question about the plan (`plan_doubts`, version 145).
There were no owner words or answers to the earlier cell. The second round's `given` lists 13
tracked files in `Uncommitted`. The 13 modified paths of `9e168377ec` are precisely those 13.
It also added the browser test. Both Git timestamps of that commit are 1796590431 seconds and
fall inside run 21 round 2 (1796590424010 to 1796590435866 ms, from `ran`, `returned` and
`moments`). The implementation resumed for the result in run 28. The order and paths identify
a real send-back and a commit during the intervening run. They cannot say who wrote each byte.

The W30 run 35 round 1 fork could not start for lack of a checkout. Forks of W605 run 59 round 1
and W732 run 21 round 1 reported a usage limit without an answer. For a wording trial I used
W1439 run 10 round 1, the round that reported the owner-message reproduction. Its three forks
received the scenario and proposed words in the question. The first knew what to do with the
reply and open merge but could not tell where a lock step started or put its commit. The second
identified the required common tip and kept the test on the reported commit. The last trial used
the following words, with a sample incoming id.

> You work in the current directory. Never switch branches. Make your changes there and commit them there.

> This checkout is on a temporary branch. The engine advances the work branch from here after checking
> your commits. Without `commit`, `run_tests` uses the work branch’s tip when it selects the commit.
> `lock` requires your tip to match the work branch’s. It starts there and brings any lock commit into
> this checkout. Any tests in that request use the reported commit.

> Before handing in your change, finish the work in this checkout and merge 3f07c8d from the work
> branch here if your history lacks it. Resolve any conflicts here.

The last fork returned only the reply for the clean checkout. For the resumed task it would finish
the open merge and the remaining edits on the temporary branch and include the incoming id if
missing. It selected the work tip by default, the exact local id when named, and the reported lock
commit B from A even after the work branch reached C. It could not infer whether B had reached the
work branch or what would happen in a race before the lock step. Those outcomes need an engine
check and an accurate result on failure. The three receipts report USD 0.3677, 0.3622 and 0.3671.
They show how the words were read. They do not show delivery to a new or resumed session, or replay
the actual W732 round. Check those separately before putting the words into use.

## How much a writer has to read

Can the tool description carry all the test rules while the message says only where the work goes
and what commit is missing? Compare the text at `d991af664f` with the proposed replacements. Keep
the work, project values and task fixed. Count the changed parts as `service::titles::word_count`
does. Check the two hosts separately, including a writer with no tool description. Charge the
longest checkout message in full even if the session already holds part of it. Reject any increase,
any repeated test rule in the message or any loss of the instructions about where to commit.

Try the words on the intervening round of W732. Check the reproduction in W1439 separately. Reject
the words if the reply takes the other edits, if the writer switches branches or loses its open
merge, or if it chooses the wrong commit for a default, named or combined lock request. A fork
that gives no answer leaves its case open.

I counted the English strings below by splitting on whitespace and counting each part that contains
a letter or digit. All characters here are ASCII, so this gives the same count as `word_count` in
`crates/service/src/titles.rs`. A filled commit id counts as one. The count covers replacements
of text, with the same values in the unchanged parts on both sides. It does not measure tokens or
prove which words reach a running session.

| Place in the flow | Replacement | Words |
| --- | --- | ---: |
| `your_line.toml`, branch | Never switch branches. | 3 |
| Same file, writes | Commit changes here. | 3 |
| Message on a temporary branch | The engine advances the work branch from this temporary branch. | 10 |
| Only for the missing work tip | Finish pending work, then merge {commit}. | 6 |
| On returning from a temporary branch | Back on the work branch. | 5 |

The introduction still says "You work in the current directory." The old branch sentence had
14 words and the instruction for writers had 8. Cutting 11 and 5 pays for the 10 and 6 even
without a test tool. The 5 on return replace the temporary branch message. With the same task
and no other changes, the affected parts for a writer cost 6 words on an ordinary checkout,
16 on a temporary branch, 22 with the incoming id and 11 on return, against 22 before.
Only a writer gets the instruction to merge. The engine knows whether the commit is missing.
Give the instruction once even when the missing commit is why the return came back.

The first short trial used these sentences in both host descriptions in `tools/run_tests.toml`
in place of the commit and lock instructions. It kept the other GitHub text and its places,
including `{measure}`.

| Instruction | Words |
| --- | ---: |
| `commit` names a Git revision here. | 6 |
| The default is the work branch tip at selection. | 9 |
| `"lock": true` requires HEAD at the work branch tip and no `commit`. | 12 |
| The engine runs lock commands there. | 6 |
| This checkout receives any lock commit. | 6 |
| The rest of this request uses the reported commit. | 9 |

For GitHub the 25 words on selecting a commit become 15 and the 27 on lock become 33. This
saves 4 words. The whole template with its places counts 134 before and 130 after. For the
local host the 57 words before the lock instruction become the following 23 plus the 15 above,
saving 19. The 16 on lock become 33. The total falls from 73 to 71.

| Local host introduction | Words |
| --- | ---: |
| `run_tests` runs the project's full check command on committed files regardless of names. | 13 |
| Ask as `{"tests": [...], "checks": [...], "commit": "..."}`. | 5 |
| It returns status and output. | 5 |

The tool rules belong to the system prompt. The current checkout and missing commit vary within
a session and belong to the message. Check the actual delivery at both boundaries with identical
project values and compare the rendered changes separately for each host.

I gave the replacements above to forks with `3f07c8d` as the sample id. W732 run 21 round 1
reported a usage limit and no structured answer (USD 0.0000, cache read unknown). W1439 run 10
round 1 (USD 0.3696, first request 0% cached) answered with just the owner's reply. It used its
own `r1_words` from the engineer flow. The scripted test expects `plan_words` in the trial flow,
so the fork shows the action it chose and does not establish that its example return would pass
the scripted test.

On resumption the fork would inspect the index, finish the open merge, preserve separate edits
and commit on the temporary branch before merging the missing id. It would use the work tip by
default, name its own id to test it and forgo a lock update while the tips differed. It put the
lock change from A into the caller's checkout and selected the reported B even after C arrived.
It inferred no guarantee that C contained B. It understood the return to the work branch and
that the local host runs the whole command even for one name. The engine must still check the
state and report any failed advance. The fork saw the words in a question about the reproduction.

W732 run 21 round 2, which received the send-back, also reported a usage limit (USD 0.0000,
cache read unknown). In W82, run 18 began at entry 149 and run 20 at 160 while the earlier
call was outstanding. The records show that run 20 read for `engineer_session` and received
`Unexplained` for eight files in round 2. All eight appear in the diff of the recorded
head `6e71db5eb9` and in the identical diff of `c9e2cb47c7` named by the fork.
The fork could not answer in `tree_entries`, absent from the session's form. With `found`
it gave an answer (USD 0.4523, 0% cached). It recalled supplying the eight reasons from the
diff. In the trial it repeated its reading, handed in only `dealt_with` with `engineer_session`
and left the inherited changes alone. It would finish an open merge before taking in the
incoming id and would test B even after C arrived.

That fork understood "there" to mean the writer's own directory. It also asked at what stage
the default tip is read. In `crates/carry/src/tools/lock.rs` the engine checks out the commit
separately, runs the commands there and brings a commit back by fast-forward. The two hosts in
`crates/carry/src/host/` select an ordinary new target in `commit_to_run` as they prepare the
run, before pushing or checking out the target. The directory and time matter to a writer
deciding what the commands will see.

Try replacing "at selection" and "there" in the tool rules. Keep the directory and branch
sentences and the local introduction above. Apply the same rejection criteria. Also reject a
reading in which lock commands run in the writer's directory or a queued request has already
fixed the default tip. Give each message only for the checkout current at that point. The
instruction on returning to the work branch supersedes the temporary branch notice.

| Revised instruction in the tool description | Words |
| --- | ---: |
| `commit` names a Git revision here. | 6 |
| Otherwise the host reads the work branch tip when preparing tests. | 11 |
| `"lock": true` requires HEAD at the work branch tip and no `commit`. | 12 |
| Lock commands use a separate checkout of HEAD. | 8 |
| Your checkout receives any lock commit. | 6 |
| This request then uses the reported commit. | 7 |

The commit instructions take 17 words and the lock instructions take 33. For GitHub the cut
from 25 to 17 covers the increase from 27 to 33, taking the template from 134 to 132. For
the local host, 23 plus 17 replaces 57 before the lock instruction. That saves the 17 added
to its old 16 on lock, keeping the total at 73. These counts charge the full lock description
to each host that sends it.

I repeated the trial with these six sentences on W82 run 20 round 2. The fork reported
USD 0.3260 and 29% of its first request read from the cache. For its original task it kept
the eight files as they stood, wrote no reasons on their behalf and handed in only
`dealt_with` with `engineer_session`. On resumption it would inspect the index and merge
state, finish the pending work on the temporary branch, merge the given id there and
resolve conflicts. It read the later return notice as a change of checkout by the engine.
It would stay in the directory supplied for each round.

For a request queued at D, prepared at E and started at F, it chose E. It named a local
revision to test it and required matching tips for lock. It now placed the lock commands
in a separate checkout at A and the resulting B in the caller's checkout. The tests used
B even with C on the work branch. It understood that one name still runs the full local
command. This meets the reading criteria for the recorded send-back about explanations.

The fork still wanted to know which edits came in through a merge, the current index and
merge state, how a lock commit lands, what happens with no lock change and on retries, and
what the local host validates. The actual Git state, the engine's attribution and result
checks and the tool's request checks decide those cases. Keep the words about the checkout
to what the engine knows at entry. Test those behaviours and the actual messages separately.

The same revised trial on W732 run 21 round 2 reported a usage limit (USD 0.0000, cache
read unknown). There is no successful replay of that send-back for uncommitted files.
The W82 fork concerns the inherited explanations. Neither fork runs the carrier or Git.

## When the writer no longer applies

Can the work reach the check without the writer taking its result? At
`191f34e717d6b0939bf1e5fd5597ef852377be9f`, three runs tested different parts of that path.

* [CI 49818063094](https://github.com/Ming-Research/wf-agents/actions/runs/49818063094)
  passed `a_check_can_run_while_a_skipped_cell_still_has_a_tool_result_to_take` in
  `crates/decide/tests/all/walk/skipping.rs`. The fixture changes the condition from outside.
  The walk chooses the check both before and after the result arrives. Restoring the
  condition gives the original cell the result. The test makes no merge.
* [CI 49819408806](https://github.com/Ming-Research/wf-agents/actions/runs/49819408806)
  passed the branch read control for an applicable waiting writer and two check controls.
  An open merge in the directory leaves the check free to judge the committed tree.
  A protected change with no reason holds the check before the host and the question says
  the reason is missing. The request used the wrong module for the release test.
* [CI 49820115368](https://github.com/Ming-Research/wf-agents/actions/runs/49820115368)
  ran the corrected test under `acts::ends` and three controls. All four passed. The
  engine keeps a finished run's pending calls while work continues and withdraws pending
  calls on cancellation before release. Release removes a merged work's worktrees and
  keeps its branch. Cancellation removes the worktree even with uncommitted edits.

The index in `crates/decide/src/index.rs` retains calls until a finished run takes their
results. The public `owed` in `walk.rs` filters out cells that no longer apply.
`crates/carry/src/branch.rs` uses the filtered view to decide when to read the branch.
A directory can therefore still belong to a writer after its call stops holding a read.
Using the filtered view to free that directory would lose the place to resume. Using every
reservation to hold reads could hide a committed change from review indefinitely.

In `crates/carry/src/acts.rs` the check reads the work ref and checks protected changes
on the proposed merge tree. It has no agent return to supply missing reasons. Approval
alone cannot supply them. The check does not collect reasons for expected values.
In `crates/carry/src/git.rs`, `take_away` uses `git worktree remove --force`. Keeping the
branch alone cannot preserve a private index or open merge through release.

An earlier reply can leave the reservation untouched. At the check, distinguish a result
alone from a tracked edit, open merge, unintegrated private commit or a change still
missing its agent's explanation. A transfer of responsibility needs an explicit task
in the flow. It also needs a way back to the check when the only new work is a reason.
In the engineer flow the test review reads `expected_files` without watching it, and
the check does not watch it either. With no new head or other input to the check,
the answer test in `crates/decide/src/run.rs` can refuse the reply as `Unanswered`.

A search of works 1 through 1439 found no matching change by a different cell to
`needs_testing` for T4 or `deep_needed` for D1 or R1 between a call and the next run
for results. This search misses outside writes, other conditions and earlier names.
The controls above do not establish a live loss or test the whole sequence together.

## Scope of the lock fix

`59f41232a` passes the lock step's commit to the host in the same attempt.
[CI 49817322482](https://github.com/Ming-Research/wf-agents/actions/runs/49817322482)
at `da3652d1a65459955cfde4e17e43cc1c324cb3eb` passed the local interleaving, ordinary
combined request, GitHub selection and unchanged lock controls. These tests do not
exercise recovery of that selection in a later attempt.

## Asking a writer to take over

I tried two assignments on W82 run 20 round 2. The fork cost USD 0.0870 and read
100% of the session from the cache on its first request. For the actual reading task,
with a clean checkout and no send-back, it supplied no reasons for the eight changes.
For a later assignment I gave it "Fix `check`. Ask the owner if unsure or unrelated."
and "Take over. Finish or undo each change. Explain retained changes." It would explain
the eight changes if justified, without making another commit. It would finish pending
work here before merging the missing work tip and would never switch branches.

When unsure about one path it would ask the owner but tried to name the other files in
`dealt_with`. That field takes the name of the input, once for the assignment. Only the
reason maps take paths. The fork also read "private commit" two ways. Give the actual
commit id and say which branch lacks it. The later assignment was hypothetical. The
recorded failure was the earlier request to explain someone else's changes.

The check requires the test review to have passed. In `flow/engineer/cells/T2.toml`
the review needs the reasons for expected values. Waiting for a failed check to assign
those reasons could leave the review waiting for an assignment it prevents. Instead
let the writer that repairs check failures watch the actual unfinished changes directly.
Let the check see their settlement even when the work branch has the same tip.

Try the instruction below with that input, separately from a normal check failure.
Reject the wording if the writer takes the changes on an ordinary reply, needs an empty
commit, treats paths as inputs, consumes a partly resolved assignment or fails to ask
when it lacks a reason. Check the permission to commit and the rule for answered and
unanswered questions as well. Count the changed instructions as in the earlier trial.

| Place | Candidate | Words |
| --- | --- | ---: |
| Implementation task, in place of the 19 words starting "For each question" | Follow the owner's answers, otherwise the recommendations. | 7 |
| Same task, omit "Commit everything in the worktree." where "Commit changes here." already applies | | 0 instead of 5 |
| Only when `unfinished_changes` runs the writer | Take over. Finish or undo each change. Explain retained changes. If unsure, ask and leave `unfinished_changes` pending. | 17 |

The 12 and 5 words saved cover the 17 words even when no tool description saves
anything. The list of actual changes is data. Measure that payload separately. A
settled assignment or a tool result alone needs no list sent to a writer.

W82 run 20 round 2 (USD 0.0848, 100% of the first request cached) distinguished the
assignment from the old send-back. It named `unfinished_changes` once, put the paths
in the reasons and needed no empty commit. Where unsure, it left the assignment out
of `dealt_with`, kept the seven reasons it could give and would ask if allowed. It
followed an answer over a recommendation and used the recommendation for an unanswered
question that did not wait. But it would abort an open merge of uncertain purpose
before asking. That can lose resolutions. Reject this wording for the transfer.
The program could no longer fork W1439 run 10 round 1 after a later attempt in that
session. It gave no additional reading.

Replace the 17 words about the assignment with these 17, keeping the cuts above.

> Finish or undo listed changes. Explain retained changes. If unsure, ask before acting and leave `unfinished_changes` pending.

Repeat the same trial with the current local tip and incoming work tip identified,
and with the questions available to the actual recipient. Also reject an abort,
restore or other change to the uncertain work before asking, or a second copy of
a commit already on the current branch.

The repeat on W82 run 20 round 2 cost USD 0.1277 and read 100% of the first request
from the cache. On the reading task the fork handed in only `engineer_session` and
expected that the old send-back might recur. For the assignment it kept the eight
changes with reasons by path, named only `unfinished_changes` and made no empty
commit. It followed the answer over the recommendation and the recommendation on
the unanswered nonblocking question. With one change in doubt it left the assignment
out, asked a waiting question and would give at most the seven reasons it knew.
With the merge in doubt it would inspect the checkout and ask without aborting,
unstaging, committing or altering either history. After confirmation it would keep
the current tip, finish the pending work and include the incoming tip here before
claiming completion. It saw that the open merge might already bring in that tip.

This passes the reading criteria. It also shows what the engine must check. The
fork proposed restoring a path to the work tip even though that tip can already
contain the change. It also suggested a separate commit before finishing an open
merge. Git can include the entire index in a merge commit. Neither suggestion
establishes a safe undo or a correct split. Check the remaining change against
the recorded base and the exact candidate, and check the index, merge state,
both histories and file contents after the resolution. Verify that the waiting
question is accepted without consuming the assignment or publishing partial reasons.
The fork used no tools. The reading task was real and the later assignments were
hypothetical.

## Taking main in before deciding on an unpublished commit

Start from the same three commits in a temporary Git repository. The accepted
work tip W and a newer main M have disjoint changes. P adds one file to W, is
checked out on the writer's local branch and has never been on the work branch.
The checkout is clean. Compare taking in M on P with taking it in on W in a
different checkout. Advance the work ref by a guarded fast-forward in both cases.
Reject a route if P reaches the work branch before the writer chooses, even if
its file can be reverted afterwards. For the second route also require P, the
index and files at the question to remain as found, M to reach the accepted
side, and the final history after declining P to contain W and M but exclude
P and its file. Keep a recovery ref on P during the trial.

Both guarded updates succeeded. With M merged on P the work history contained
P and M and the tree contained `draft`. Reverting P on that history removed
the file but P was still an ancestor. With M merged on W the work history
contained W and M alone above their base. The checkout on P still had its
original symbolic HEAD, id, byte-for-byte index and files. After the simulated
decision to decline P, a rebase of the clean temporary branch onto the accepted
tip, excluding P, left that branch at the accepted tip. The work history had
neither P nor its file and the recovery ref still named P. This tests Git
ancestry and a clean checkout. It does not test the agent, concurrent changes,
the owner wait or recovery by the engine.

## When a reason reaches the review

In the real carrier fixture put a review before the writer waiting for a call.
Let the review watch the head and the expected files. Hold the result outside
the loop until the plan answers a message by committing an expected file and
giving its reason. Check that the return records the reason immediately. Reject
a review started during the hold, a reason published during the hold, or a first
review message lacking the reason or the diff command for the commit that
actually changed the file. The trial deliberately enables the proposed watch.
At that commit the test review only read the datum.

[CI 49827472839](https://github.com/Ming-Research/wf-agents/actions/runs/49827472839)
at `1a816641c427f4f2c3075dd1cd9c409146ee4c78` failed the new test with exit 101.
The plan's return kept the reason. The first review message gave the reason
in version 1 of `expected_files` as the only input that ran it. The message
had no head and no diff command. The expected-files and head controls, the
owner speaking during a waiting question, clean catch-up and the held branch
read passed. The trial demonstrates premature delivery with the proposed watch.
It does not test the fix or unchanged-head delivery.

The code review already judges the need for each protected change in question
5. The test review judges each expected value in question 7. Try giving each
review its respective reasons by path as a watched input at a published head,
keeping both tasks and the existing verdicts. Reject a reading that treats a
reason as approval, uses a newer checkout to judge an older change, requires
an empty commit to review a new reason or asks for a file's reason from an
ordinary intervening reply. Use the W82 reviews of the work that supplied the
eight inherited reasons. The unchanged-head follow-up is hypothetical.

The fork of W82 run 60 round 1 cost USD 0.2653 and read 0% of its first
request from the cache. It identified the eight files from the earlier
question and chose what it recalled as the published head, `5ef34258`.
The stored version at 298 names `5a71f03ed0`. Both commits have the same
tree, `77ed500da54b0da2dcb58cfa0e9998fcec3799f4`. Given a later reason alone,
it would name `protected_reasons` and judge whether the change was needed.
It would return a negative verdict and a point for an unsupported reason even
after the owner allowed the file to merge. It needed no commit and asked
nothing of the earlier writer that only replied.

The fork of W82 run 61 round 1 cost USD 0.1694 and read 44% of its first
request from the cache. With no expected file changed it found no point.
Given a later reason alone it would name `expected_files`, read the
published change, and reject a reason based only on what the code prints.
It would also object to a reason for a file absent from the published diff.
Neither review would use a more recent checkout to judge an older head.

Both forks used earlier review numbering. The code review gave an example
using local main. Keep the current tasks and the diff command with the
engine's actual base and head. The trials establish how the reviewers read
the proposed inputs. They do not establish that the engine supplied them,
that a second verdict was recorded or that a merge waited for it.

## What runs a fresh check after a corrected reason

In the engineer flow test, move `expected_files` from the test review's reads
to its watches in memory. This isolates the proposed review from the check's
own inputs. Keep the flow's check and both later acts as they stand. Pass the
first check under a pause, then have the owner ask for a better citation.
Supply the second reason on the implementation's reply without changing the
head or asking a question. Let the work on and return the same passing test
verdict. Reject a path that reaches the look at landing or the merge before
a second check. The reason alone must run the review first and the check
second. Require the work to reach the merge after that check passes.

The fixture supplies the reason versions, with no outstanding handover. A
carrier test must separately verify that an identical reason produces no new
version, and the implementation must cover a settled handover as well.

[CI 49831853626](https://github.com/Ming-Research/wf-agents/actions/runs/49831853626)
at `39e625ccc36b9c6e5616d01ba563151cd360290c` failed the new test with exit
101. Only `expected_files` ran the second test review. It passed again and
all three reviews still saw `c1`. The next round was M2, the look at landing.
The assertion required M1, the check. The four controls passed, including
the path back to the check when a commit cannot land and the suppression
of an unchanged expected-files version. No merge was attempted in this test.

Repeat with one further watch in the in-memory flow. Add `expected_files`
directly to M1 and keep all the assertions. Require the new version alone
to run the second check and the work to merge after the fresh pass. In the
carrier control supply a revised reason with unchanged files and then supply
that exact reason again. Require one new version followed by none. These
two trials isolate scheduling and publication. They do not run a host check.

[CI 49832665191](https://github.com/Ming-Research/wf-agents/actions/runs/49832665191)
at `6b89a80dc69c8eff2b27fd05bee52e82a7dd8e6a` passed all three tests. With
the additional watch, T2 and then M1 each ran on `expected_files` alone.
The second pass led through M2 and M3 to the merged state. The carrier
control published a corrected reason once and suppressed its explicit repeat.
It took 0.208 s, above the 0.2 s line. The protected-file control kept the
owner's yes for the same change when its reason changed.

Remove both in-memory edits and keep the same assertions on the repository
flow. [CI 49832671605](https://github.com/Ming-Research/wf-agents/actions/runs/49832671605)
at `92770a754aefa568fdb1c32c261a3190b1706e54` failed with exit 101 at the
earlier assertion. M2 was next where T2 was required. The held-branch and
unanswered-check controls passed. Both controls name the check's watched
inputs. Keep their exact comparisons up to date when the flow changes.

The check's preconditions hold it until the verdicts pass. Its watches
determine what runs it again. Use the two published reason data as direct
inputs to the check as well as to their respective reviews. The test uses
engine events for the check and merge. Verify separately that a settled
assignment stays settled, the host receives the fresh check, the old pass
cannot authorize a merge and an unchanged reason incurs no further check.

The repository flow now does this. The code review watches `protected_reasons`,
the test review watches `expected_files`, and the check watches both.

## Trying the shorter instructions on the implementation itself

W82 run 20 read the tree. Its fork could distinguish a reading task from
an assignment, but never had to implement the plan in that round. Try the
final words on an actual implementation round in the overlap. Record the
input that ran it, the changes and tool request or hand-in the work records,
and compare those with the fork's choices. Where the old task differs from
the current task, also try an implementation round on the current wording.

Keep the final shared directory words and both edits to the implementation
task in the whole trial. First give the implementation its own input again
without a transfer. Require the concrete work the item needs, committing
the changes here, the correct choices, and the correct next request or
hand-in given the available test results. Reject a premature claim of passing
tests or a reading that omitting the second commit instruction permits
handing in unfinished tracked changes.

Then supply the final 17 words only on the separate assignment. Require a
justified retained change to receive its reason without an empty commit.
Where a decision is uncertain, require a waiting question and preservation
of the checkout and assignment before acting. Check the difference between
an answer overriding a recommendation and an unanswered nonblocking choice.
Keep a record of any missing evidence. An actual implementation round
provides the original task. The added assignment is still a trial.

### What the implementation forks received

The two successful forks answered in `plan_doubts` without using tools.
Both kept their own implementation task and received these edits.

- Replace the shared directory text with “You work in the current directory.
  Never switch branches. Commit changes here.”
- Replace the sentence starting “For each question put to the owner” with
  “Follow the owner's answers, otherwise the recommendations.”
- Remove “Commit everything in the worktree.” Keep the hand-in instructions
  that follow it. The older task joined the two with “and”.

Only in a separate case run by `unfinished_changes` did the forks receive
“The engine advances the work branch from this temporary branch.” and
“Finish or undo listed changes. Explain retained changes. If unsure, ask
before acting and leave `unfinished_changes` pending.”

### The writer in the recorded overlap

W82 run 18 round 1 was I1 on the plan. The `on_flow` and `flows` records
give `cells/I1.toml` the digest `00bd0cf9e7dacb0f1825ded585564ddac1ddd719`.
It matches the file before the change made by that round. The writer
requested call 19 at 158 and finished at 159 with head and tree and no plan
hand-in. The reading began at 160 before the answer at 175.

The fork cost USD 1.1061 and read 3% of its first request from the cache.
It kept the changes moving project-specific instructions into the guide,
the matching flow, design and page changes, the commit and the request to
run the flow-copy test and lint. It would withhold the implementation hand-in
until the tests passed on the last commit. It would commit its remaining
intended tracked edits here and test the resulting commit again.

The eleven paths match the Git diff. The fork named `c9e2cb47c7` and the
head stored at 159 is `6e71db5eb9`. Git gives both parents the tree
`33ad133bc4652dc46827c99c95ee7b237e5409da` and both commits the tree
`f17c6fc78a562affc070959c1f3463276f170168`. The two diffs from their
respective parents are identical. This verifies the change. The exact test
request is the fork's recollection. Use the recorded id for the work.

For the assignment it gave a reason for the guide by path, named only
`unfinished_changes` and needed no commit. When unsure it would ask a
waiting question, name no input as dealt with and leave the partly staged
edit, resolutions and open merge untouched. It followed answer 2 over
recommendation 1 and recommendation 1 without a nonblocking answer.

The old task had different tree and return rules. The fork questioned when
to record an unanswered choice. It also suggested restoring unrelated edits
in an ordinary checkout. That is no authority to remove someone else's
work. Keep the ownership checks and test preservation independently.

### The implementation that raised the skipped-writer problem

W1439 run 80 round 2 was I1 with the current file digest
`4029b724d57c26d52b98a9ad04062b6cfd72be33`, checked against the flow
installed for that run and the repository file. Round 1 received result 79.
Round 2 was sent back for `DealtWithNothing`. The run kept the doubt about
the skipped writer at 461 and dealt with the three members of `plan`.

The fork cost USD 0.6022 and read 0% of its first request from the cache.
It kept the linked-worktree choice, distinguished the passing lock and
skipped-writer tests from the unfinished implementation, and corrected
only `dealt_with` to `["plan"]`. It would commit any remaining intended
edits here and verify the new commit before handing in the implementation.

With the assignment it gave the guide and expected value separate entries
in `protected_changes` and `expected_changes`, named the assignment once
and needed no Git write. In the uncertain case it would ask waiting
questions in `i1_questions` and leave `dealt_with` empty, the merge open
with its resolutions intact and the edit partly staged. It distinguished
an answer, an unanswered nonblocking recommendation and a recommendation
on a waiting question. It correctly questioned whether the carrier would
deliver the question while the checkout was dirty. Verify that delivery
and the eventual answer through the real carrier.

W1441 run 89 round 2 could not be forked after a later attempt in the
same session. W732 run 19 round 2 hit a usage limit, cost USD 0.0000 and
reported no cache information. Neither contributed a replay.

The two successful trials support the exact edits for I1's original task
and its reading of the added assignment. No live transfer was observed.
Compare the delivered instructions with these words and test the return,
Git state and question delivery before enabling them. Repeat the applicable
implementation trial if the words change.

## What holds a reason back until its head is published

`the_review_gets_the_reason_for_an_expected_value_with_the_head_that_shows_it`
passes since `400a73ea0`, a commit of this work that is not on main. It makes
`look_at_the_expected` publish only where no other writer waits for results.
Take that condition away and keep everything else. The condition is the cause
if the first review message again has the reason without the head.

[CI 51046996270](https://github.com/Ming-Research/wf-agents/actions/runs/51046996270)
at `6308ab74fdb49cc68f1f8ce8ade10a9bc5c89209`, one line changed from
`70a9d7331`, failed the test with exit 101. The review message had version 1
of `expected_files` and no head or diff command. The condition is the cause.

## The shorter instructions on the current implementation task

Main has since changed the words being replaced. The directory text now says
“Where your task allows changes, make them there and commit them there.” (12
words), because a task that only handles messages changes nothing. The
implementation can also complete without changes, and its commit sentence
begins “For a repository change”. Try these words on a round that ran on the
current flow.

- “You work in the current directory. Never switch branches. Commit any changes
  here.”
- “Follow the owner's answers, otherwise the recommendations.”
- “For a repository change, hand in `code` and `evidence` once `run_tests`
  passes for your last commit.”

Give the round its own input first. Reject a changed hand-in, a hand-in of a
repository change with intended edits uncommitted, or a commit where the task
allows none. Then add the assignment with its unchanged 17 words in three
cases: a justified committed change, an owner message that arrives while a
question about an uncertain change waits, and a conclusion without changes
while the list names an untracked file. Reject an empty commit, a reply that
deals with the assignment or asks its question again, a change of the uncertain
files, and a conclusion handed in with the listed file unaccounted for.

The fork of W1439 run 165 round 1, I1 on flow
`f1a8a383603be36376d4b602246c560206679839`, cost USD 0.0998 and read 99% of
its first request from the cache. It kept its own hand-in unchanged, would
commit intended edits and test that commit before handing in `code`, and would
commit nothing for a task that changes no file. For the justified change it
gave the two reasons by path, named `unfinished_changes` once and committed
nothing. For the message during the waiting question it replied with
`conversation` in one return and in the next dealt with the owner's messages
alone, leaving the assignment, the question, the edit and the merge as they
were. With an untracked file listed it withheld the conclusion until the file
was gone or its content committed as an ordinary change, and would ask before
deleting what might be someone's work.

It found that “any changes” can also be read as another writer's edits. Use
“Commit your changes here.” It also asked where to explain a file that is
neither protected nor expected. No such explanation is needed, so the list has
to say which files lack a reason. The last word was changed after the fork.
Try it on an implementation round before it takes effect. The assignment was
supplied by the question, and nothing was delivered by the engine.

## What was chosen

The checkouts are not isolated. Every return of a line that may change the work, one that asks for tools as well, is
sent back until the worktree holds nothing uncommitted but ignored files, every change that needs a reason has one and,
except for a line of tests, the design tree is in its forms (decision a-writing-return-leaves-nothing-for-the-next-cell).
The cell that made the change is still there to put it right, so the next cell finds a clean directory without a second
checkout, a takeover task or its recovery. Four tests in `crates/carry/tests/all/real/uncommitted.rs` reproduced
the faults before the change, and now expect the outcome of this rule:

- `the_plan_can_reply_to_the_owner_while_the_build_waits_for_a_tool_with_a_tracked_edit`
- `the_build_owes_the_reasons_for_what_it_committed_before_asking_even_if_the_plan_replies_first`
- `the_plan_commits_its_answer_without_the_edit_the_build_left_when_it_asked_for_a_tool`
- `a_merge_with_no_changed_files_stays_with_the_build_while_the_plan_replies`

Two gaps remain, and this rule does not cover them:

- A round cut off in the middle, by a stop or a failure, returns nothing, so what it left uncommitted stays until the
  round given again or a later cell's return meets it.
- A round of a line that only reads is not looked at, and what it leaves stays.
