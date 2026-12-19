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

## Creating a local merge commit (#1454)

[Fast run 49817737049](https://github.com/Ming-Research/wf-agents/actions/runs/49817737049) ran the three tests on
`9a19632c58b2deb5a240e7d759a1ef52e35288eb`. Each called the engine's merge act with the local host and no checked
commit. Each used a separate Git repository and first checked that Git ignored the owner's file. All three failed
with exit 101 at the assertion that reads the file. The same path held the work's bytes. Where an incoming file
needed a directory in place of the ignored file, or a file in place of the directory holding it, the ignored file
could no longer be read at its path.
The [test job](https://github.com/Ming-Research/wf-agents/actions/runs/49817737049/job/153491466765) shows
the three panics at `local_host.rs:49`. The test step exited 1.

A separate Git 2.54.0 probe on December 16, 2026 used fresh repositories, the engine's `SAFE` arguments and branches
that had diverged. It compared `git merge --no-ff --no-overwrite-ignore -m <message> <work>` with making a two-parent
commit using `git merge-tree --write-tree` and `git commit-tree`, then giving it to
`git merge --ff-only --quiet --no-overwrite-ignore`.

| Incoming path | Ignored file | Direct merge with the flag | Prepared commit with protected fast-forward |
| --- | --- | --- | --- |
| `notes` | `notes` | Exit 0, main moved, bytes overwritten | Exit 1, main and bytes kept, Git named `notes` |
| `notes/entry` | `notes` | Exit 0, main moved, file replaced by a directory | Exit 1, main and bytes kept, Git named `notes` |
| `notes` | `notes/entry` | Exit 0, main moved, directory replaced by a file | Exit 1, main and bytes kept, Git named `notes` |
| `other` | `notes` | Exit 0, main moved, ignored file kept | Exit 0, main moved, ignored file kept |

Preparing the commit this way can change the merge result. On two branches that edited the same line of `base`, with
`branch.main.mergeOptions` set to `-X ours`, plain `merge-tree --write-tree` exited 1. The direct merge exited 0 with
main's text. A preflight using plain `merge-tree` followed by the current merge has the same gap between the tree it
checks and the merge it actually runs.

### Which checkout can run the merge?

Can a check before the merge protect everything it writes, even on failure, and still let the configured merge
succeed? Compare a dry run of Git's three-tree update and a trial of the configured merge in a spare checkout
with running the merge there once and advancing main to its result. Use disposable repositories with the same
base and tips for each comparison. Use the direct merge without an obstruction as the reference for the tree,
parents, message and conflict paths. Reject a preview if it misses a write, blocks a clean merge or has to repeat
a merge whose result can change. Reject a separate checkout if it loses the branch's options, changes the
result or leaves a merge behind. Check the landing separately. It must use the prepared commit itself, refuse
an obstruction with its path and preserve main, the index and the owner's files. After removing the obstruction
it must work, and the landed commit must be identifiable on retry.

### What the comparison showed on December 16, 2026

These were command probes in temporary repositories with the engine's `SAFE` arguments and an explicit author and
committer. The probes used Git 2.54.0 (Apple Git-157) unless they name both versions. The starting commit held
`base`. Main and the work each changed its one line, and the work added `notes`. For the cases without a content
conflict, main added `side` instead. A file to keep had different bytes and an entry in `.git/info/exclude`.
The probe compared HEAD, index entries (`ls-files -s`), porcelain status, the presence of `MERGE_HEAD`, directory
entries and file bytes outside `.git`. It checked removal by looking for the directory and listing the worktrees.

**A failed merge writes files too.** With ignored `notes`, `git read-tree -n -m -u <base> <main> <work>` exited 0.
The direct merge exited 1 with a conflict in `base` and wrote the incoming bytes to `notes`. Then `merge --abort`
exited 0 and restored the old index, main and tracked status. The owner's `notes` was gone. In a detached worktree
at main, the same merge reported the same conflict and wrote the incoming file there. Removing the worktree with
`worktree remove --force` left the original checkout unchanged. With only an unrelated ignored file, the direct
and detached merges gave identical conflict output and exit status.

**Even a preview of the right tree can go stale.** With `branch.main.mergeOptions=-X ours`, the detached merge
described below added only `notes`. In two fresh repositories `diff --no-renames --name-only -z` from main to
the result gave `notes`, and `ls-files --others --ignored --exclude-standard -z` gave only `other`. The probe
then wrote ignored `notes` in each checkout. Repeating the merge there exited 0 and overwrote it. Advancing to
the prepared commit with the protected command below exited 1, named `notes` and kept the checkout unchanged.
Even after preparing the commit, `read-tree -n -m -u <main> <result>` exited 0 with the obstruction present.

**Which options the spare checkout reads.** A plain detached merge missed main's `-X ours` and exited 1.
Conversely, with no options on main and `branch.HEAD.mergeOptions=-s ours`, it dropped the addition. The probe
used `worktree add --detach --force <dir> <main-id>`, then `merge --no-ff -m <message> <work-id>` there. It gave
Git the effective `branch.<main>.mergeOptions` as `branch.HEAD.mergeOptions` for this command alone, using the
already requested `--no-ff` when absent. Git parsed the value. With `-X ours` the result kept main's line and
added `notes`. With `-s ours` it kept main's entire tree. On Git 2.54.0 and 2.56.1, both results matched the
unobstructed direct merge in tree, ordered parents and message. A configured `-X ours --no-commit` exited 0
with HEAD still at the starting commit and a pending merge. Success alone cannot identify a commit to land.

A global `includeIf "onbranch:main"` supplying `pull.twohead=ours` applied only on main. Copying the branch
options alone left the detached merge in conflict where main succeeded. On both versions, reading the two
settings in the original checkout with `git config --null --get-regexp '^(branch\..*\.mergeoptions|pull\.twohead)$'`
and giving Git the last matching values for the actual main branch and `pull.twohead` (default `ort`) matched
the direct merge. The probe used separate `GIT_CONFIG_KEY_n` and `GIT_CONFIG_VALUE_n` pairs and `GIT_CONFIG_COUNT`.
It tried the conditional branch option `-X ours`, the conditional strategy `ours`, and `subtree` with the explicit
branch option `-s ort -X ours`. With neither key present, the lookup exited 1 with no output. With `-s ours`
and then `-X ours` set for the same branch, it returned both in order and the direct merge used the latter.
The comparison covers these settings. Other rules conditional on the checkout can differ.

Another trial checked out main twice with `--force`, merged with `--no-ff --no-commit`, detached the spare HEAD
with `update-ref --no-deref` and ran `commit --no-edit`. It matched the direct merge with `-X ours` and with
`-X ours --log`, but lost the sign-off with `-X ours --signoff`. Doing the entire merge detached kept it and
never required a second checkout attached to the owner's branch.

**Only the prepared commit may land.** With `branch.main.mergeOptions=-s subtree`, the existing
`merge --ff-only --quiet --no-overwrite-ignore <result>` exited 0, made another merge commit and overwrote
ignored `notes`. Setting only `pull.twohead=subtree` gave the same failure. With `-s ours` it made an extra
commit even with no obstruction. After the extra merge with `-s subtree`, the work was an ancestor but the
first-parent walk found no commit with the work as its second parent.

For the advance alone the probe supplied `branch.<main>.mergeOptions=-s ort` through Git's environment pairs.
This replaces the branch options and gives an explicit strategy so Git does not select `pull.twohead`. The
command still requires a fast-forward and refuses to overwrite ignored paths. The repository settings stay intact.

| Case | Result |
| --- | --- |
| `-s subtree`, incoming `notes`, ignored `notes` or `notes/child` | Both versions exited 1, named `notes` and preserved the checkout. |
| `-X ours`, incoming `notes/child`, ignored `notes` | Exit 1, named `notes` and preserved the checkout. |
| `-s ours`, incoming and ignored `notes` | Both versions advanced to exactly the prepared commit and kept the ignored bytes. The result added no file. |
| `pull.twohead=subtree`, incoming `notes/child`, ignored `notes` | Both versions put `child` at the root, advanced to exactly the prepared commit and kept `notes`. |
| Main gained a separate commit before landing | Exit 128, checkout unchanged. |
| Main named `rel=v1`, with `-s subtree` | Both versions refused the collision and then advanced to the exact commit once the file moved. |

With `-X ours --overwrite-ignore`, a refused advance left the checkout unchanged. After moving the ignored file
aside and preparing the merge again, the advance exited 0. The saved bytes survived, the work branch did not move,
and main pointed to the prepared commit with the old main and work tips as parents in that order. In a retry
probe with a further commit on main, `merge-base --is-ancestor <work> HEAD` exited 0 and the first-parent walk
with `rev-list --first-parent --parents HEAD` found the original merge by its second parent. Main stayed put.

### Git at the supported minimum

`docs/installing.md` requires Git 2.41 or newer. For 2.41.0 the evidence comes from reading the source.
The [merge-tree options](https://github.com/git/git/blob/v2.41.0/builtin/merge-tree.c#L493-L519) have no
`-X` or `-s`, so passing main's strategy options on to that command cannot cover the supported range.
The [merge command](https://github.com/git/git/blob/v2.41.0/builtin/merge.c#L1239-L1258) resolves HEAD and
reads the branch options before the arguments. A [direct ref](https://github.com/git/git/blob/v2.41.0/refs.c#L1765-L1770)
resolves to its own name. [Git configuration](https://git-scm.com/docs/git-config/2.41.0) supports the runtime
key and value pairs and NUL-terminated output. The [strategy selection](https://github.com/git/git/blob/v2.41.0/builtin/merge.c#L1435-L1447)
can turn off fast-forwarding after option parsing. The [ort checkout](https://github.com/git/git/blob/v2.41.0/merge-ort.c#L4112)
disables preservation of ignored files. The [fast-forward checkout](https://github.com/git/git/blob/v2.41.0/merge.c#L75-L81)
sets it from the overwrite option. This affects [which files Git excludes](https://github.com/git/git/blob/v2.41.0/unpack-trees.c#L1777-L1781)
and the [directory check](https://github.com/git/git/blob/v2.41.0/unpack-trees.c#L2196-L2206).

### Which local inputs change the result?

Can a detached merge preserve the original branch's decisions on renames, line endings and file attributes?
Compare an unobstructed direct merge with the same tips in a detached checkout, first with the two strategy
settings alone and then with main's effective rename and normalization settings and untracked attribute files.
Compare exit status, conflict paths, index entries and successful trees. Reject a preparation that changes a
conflict into a success or the reverse, changes the result, follows an attribute link, stages a local file or
lets landing replace an ignored attribute file.

On December 16, 2026 the probe used the same Git arguments as above in fresh repositories. A global
`includeIf "onbranch:main"` supplied one setting at a time. The probe ran the merge in two detached
checkouts at the same main tip, then on main. It compared the result of each command with the direct merge,
including the conflict paths, `ls-files -s -z` output and the tree of a successful merge.

| Input on main | Detached with only the two strategy settings | Direct and with the input restored |
| --- | --- | --- |
| `merge.renames=false` or `diff.renames=false`, main renamed a file the work edited | Exit 0, applied the edit to the new name | Exit 1, modify/delete conflict at the old name |
| `merge.renameLimit=1` or `diff.renameLimit=1`, main renamed and edited two files and the work edited one | Exit 0, applied the edit | Exit 1, modify/delete conflict at the old name |
| `merge.directoryRenames=true`, main moved a directory where the work added a file | Exit 1, file location conflict | Exit 0, added the file under the new directory |
| `merge.renormalize=true`, main set `text eol=lf` and normalized a CRLF file whose last line the work changed | Exit 1, content conflict | Exit 0, incorporated the edit |
| Ignored root and nested `.gitattributes` each set `merge=union` for a file both sides edited | Exit 1, two content conflicts | Exit 0, merged both files |

Git 2.54.0 gave these results. Git 2.56.1 gave the same results on the cases other than the two limits, which
were only tried on 2.54.0. The probe extended the same NUL-delimited configuration read to include the six keys
above. These are the [rename and normalization settings Git 2.41 reads](https://github.com/git/git/blob/v2.41.0/merge-recursive.c#L3614-L3639).
The probe passed the effective values to Git for the detached merge alone. A local conditional include with
`merge.renames=false` also reproduced the first case on 2.54.0.

A key with no value needs care. With a bare `merge.directoryRenames`, the direct merge exited 128 for a missing
value. Giving it the value `true` instead made the merge succeed. Passing the bare key with `-c` preserved the
failure on both versions. A bare `merge.renormalize` worked directly and with `-c` on 2.54.0.

The probe listed local rules with `git ls-files --others -z -- ':(glob)**/.gitattributes'` without standard
exclusions. It copied only regular files at their relative paths into the spare checkout, leaving them unstaged.
Both versions listed a symbolic link named `.gitattributes`. Skipping it preserved the direct merge's conflict,
as [Git leaves attribute links alone](https://git-scm.com/docs/gitattributes/2.41.0).

On 2.54.0 a protected advance after a union merge kept both lines and the original ignored files. The local
attribute file was absent from the resulting index. When the work added `.gitattributes`, added a file under
that name, or replaced a directory holding an ignored `.gitattributes` with a file, preparation succeeded and
the advance exited 1. It named the obstructing path and kept the owner's tip, files, index and merge state.

### Driver selection, configuration and a moved base

Can the existing configuration guard supply the driver rules that the detached checkout needs? Compare the
guard's NUL-delimited listing on main and in another checkout, including bare keys, empty and multiline values.
Compare direct merges with detached merges before and after carrying over the default driver and attributes
file. Reject a different conflict outcome or tree, or reading a relative path in the wrong checkout. To test
whether the final check of main's ID matters, move main to the other parent of a prepared merge. See whether
the protected fast-forward alone refuses it.

On December 16, 2026 Git 2.54.0 and 2.56.1 gave the following results with the same `SAFE` arguments as above.
Both tips changed the only line of `f`. A global conditional include applied to main alone. The comparison used
fresh worktrees at the original main tip and the same work commit for every merge in a row.

| Rule on main | Detached without the rule | Direct and detached with the rule |
| --- | --- | --- |
| `merge.default=union` | Exit 1, conflict in `f` | Exit 0, main's line followed by the work's |
| `merge.default=text` overriding a global `union` | Exit 0, both lines | Exit 1, conflict in `f` |
| `core.attributesFile` naming an ignored `local rules` file containing `f merge=union` | Exit 1, conflict in `f` | Exit 0 with the file's absolute path, both lines |
| `core.attributesFile=~/global-rules` with the same rule under the temporary home | Exit 1, conflict in `f` | Exit 0 with the original setting, both lines |

The restored cases matched the direct merge's index entries, file bytes, conflict messages and HEAD tree.
Passing the relative name `local rules` unchanged gave a conflict in the spare checkout. Resolving it from the
owner's checkout restored the union merge. Git 2.41 [selects the default driver](https://github.com/git/git/blob/v2.41.0/ll-merge.c#L310-L338)
when the attribute is unspecified and [reads the configured attributes file](https://github.com/git/git/blob/v2.41.0/attr.c#L870-L879).
Git [expands home and installation prefixes](https://github.com/git/git/blob/v2.41.0/path.c#L693-L724) itself.

The probe took both settings from `git config --null --list --show-scope --includes`. Each pair of NUL-terminated
fields held a scope and an entry. The first newline inside the entry separated the key from the value. A bare
key had no newline, an empty value had a final newline, and further newlines and tabs belonged to the value.
In the line-oriented output, a value containing a newline followed by `local`, a tab and `filter.x.clean=second`
produced a line that looked like a separate local setting. The NUL-delimited output kept it in one value.
Both versions distinguished global, local, worktree and command scopes. Main's listing contained both defaults
in order, the detached listing only the global one. Each checkout gave its own worktree value. This agrees with
Git 2.41's [scope and entry writer](https://github.com/git/git/blob/v2.41.0/builtin/config.c#L197-L222)
and [NUL delimiters](https://github.com/git/git/blob/v2.41.0/builtin/config.c#L706-L710).

In a separate repository the work was one commit ahead of main. The probe made a detached merge, verified
its ordered parents with `rev-list --parents -1 HEAD` and removed the spare checkout. It advanced main to the
work tip. That tip differed from the saved main ID but was the merge's second parent. On both versions the
protected fast-forward to the prepared commit then exited 0 and moved main again. Checking the saved main ID
distinguishes this case from an unchanged base at the time of the read.

### Review probes of preparation and landing

The review cases below were reproduced with Git 2.54.0 (Apple Git-157) in separate temporary repositories,
using the engine's `SAFE` options. No owner's repository was used.

| Case | Result |
| --- | --- |
| After reading the checked-out branch and `HEAD`, advance main to the candidate's second parent | The protected fast-forward exited 0 and advanced main again. |
| After the same reads, switch to another branch at the saved first parent | The command exited 0, advanced the other branch and left main at the saved first parent. |
| A local `includeIf.gitdir:**/worktrees/spare.path` supplies `core.pager` to the detached checkout | Neither the owner's checkout nor the work's checkout listed the key. After `worktree add --no-checkout`, Git listed the key in the spare's local scope before writing any files there. The probe read the setting without invoking the pager. |
| The same include supplies `merge.default=union`, with this key absent on main | The direct merge exited 1 with a content conflict. A detached merge with the current branch-options and two-head defaults supplied exited 0 and kept both lines. |
| An untracked `.gitignore` ignores the owner's local `.gitattributes`, and the work adds a tracked `.gitattributes` while both branches edit `f` | The direct merge reported a content conflict in `f`. After copying the attribute file alone, the detached merge stopped at the untracked `.gitattributes` and did not report the content conflict. |
| An ignored `.GITATTRIBUTES` supplies `merge=union` on the case-insensitive volume | Git opened the file as `.gitattributes` and the direct merge exited 0. The exact glob returned no file, and the detached merge exited 1 with a content conflict. |
| A detached worktree's path contains a newline | The line-oriented porcelain listing did not supply a path the cleanup could match. `worktree list --porcelain -z` named the exact path. After explicit removal, both the directory and the registration were gone. |

The probes confirm that the final checkout read and a later fast-forward do not bind the same branch and commit.
They also show that the linked checkout's configuration and the copied rule files can change what Git merges or what
it reports. The passing regression tests run with stable checkout state and do not cover these review cases.

### Binding checkout and branch

Can Git keep the checked-out branch and the first parent fixed while applying the candidate? Compare a prepared
reference transaction with the separate reads above. Try a changed tip, a different branch at the same tip,
a switch while the reference is locked, an ignored obstruction and an interrupted update. Reject an operation
that writes before establishing the branch and base, overwrites ignored content, advances the wrong branch or
reports a partial update as a success.

Can a private checkout start with only the owner's merge rules and keep untracked attributes out of the file
update? Compare the review cases against direct Git, including missing settings, attributes whose names differ
in case and an incoming attribute file. Reject a change to conflict paths or content, a checkout before its
configuration is known, or a leftover checkout after reported cleanup.

On December 16, 2026 the first probes below used Git 2.54.0 (Apple Git-157) with the engine's `SAFE`
arguments in temporary repositories. A is the original main tip, H the work tip and C the prepared merge
with parents A and H in that order. The tests compared the symbolic branch, both local branch tips,
`ls-files --stage` and the files on disk. They used no owner's data.

* `read-tree -m -u A C` exited 0 and replaced ignored `notes` and, separately, a directory with an ignored
  `notes/entry`. Git 2.41 [turns off protection for ignored files here](https://github.com/git/git/blob/v2.41.0/builtin/read-tree.c#L209-L211).
* The probe kept the input of `update-ref --stdin` open, sent `start`, `update HEAD C A` and `prepare` on
  separate lines, and waited for `start: ok` and `prepare: ok`. With main already at H it failed with exit
  128. On another branch at A it prepared successfully. Reading the full symbolic HEAD while prepared
  distinguished that branch. Aborting left it and main alone. Git 2.41 [flushes each reply](https://github.com/git/git/blob/v2.41.0/builtin/update-ref.c#L289-L342)
  and the [files backend follows the symbolic reference under lock](https://github.com/git/git/blob/v2.41.0/refs/files-backend.c#L2335-L2408).
* With the reference locks alone, `switch work` exited 128 but put the incoming file in both the checkout
  and the index. Reserving the real index with an exclusive `index.lock` before preparing the update
  prevented both changes.
* A private repository made C and moved its own HEAD back to A. With its Git directory, the owner's working
  directory and a copy of the owner's index, `checkout --quiet --no-overwrite-ignore --detach C` wrote
  the files and updated only the copy and private HEAD. Git 2.41 [sets the checkout protection flag](https://github.com/git/git/blob/v2.41.0/builtin/checkout.c#L692-L710).
  On diverged branches, incoming `notes` over ignored `notes`, incoming `notes/entry` over ignored `notes`
  and incoming `notes` over ignored `notes/entry` each exited 1 and named `notes`. Aborting and discarding
  the copy left the original state and no locks. In an unobstructed run the checkout was clean against C.
* Closing the transaction input after checkout but before committing the reference or installing the index
  left the incoming file untracked. Main and the active index were still at A. The reference command exited
  **zero** without a commit reply. [Git aborts a started transaction on EOF](https://github.com/git/git/blob/v2.41.0/Documentation/git-update-ref.txt#L112-L129).
  Neither this abort nor a successful exit says what happened to the working files.

### Where the merge gets its rules

In the same temporary setup, a linked checkout made with `--no-checkout` already listed the extra pager
and default driver of the review probe. A private `init --template= --initial-branch=main` with system and
global configuration disabled had only its Git directory when the probe read the scoped configuration.
It had no extra pager. With the default absent on main and union in the linked checkout, the private and
direct merges both reported a conflict in `f`. With union on main and text in the linked checkout, passing
the owner's union setting gave success and identical trees. This tests the source of the settings and
one driver, not every possible Git configuration.

The probe listed untracked names with `ls-files --others -z -- ':(icase,glob)**/.gitattributes'` and
opened the conventional spelling under each parent on the owner's volume. It added each local rule to
a separate index based on A and used its tree as the attribute source for the real merge. Git 2.41
[takes `--attr-source`](https://github.com/git/git/blob/v2.41.0/git.c#L318-L333) and
[reads every attribute lookup from that tree](https://github.com/git/git/blob/v2.41.0/attr.c#L1174-L1213). With a local text rule ignored by an untracked ignore file and an incoming tracked
attribute file, direct and private merges both reported the conflict in `f` and had the same index stages.
Changing the rule to union gave the same successful tree, including the incoming rule file. An uppercase
local name on the case-insensitive volume gave both lines of `f` in both merges and no tracked rule file.

### Trying the steps together

Git 2.54.0 and 2.56.1 both ran the following sequence. The private repository read the project's objects
through [an alternate object directory](https://github.com/git/git/blob/v2.41.0/Documentation/git.txt#L439-L465).
It wrote its own objects. For the local union rule, the probe used `read-tree A` with another private index,
`hash-object -w --no-filters --stdin-paths` with a numbered private copy, `update-index -z --index-info` and
`write-tree`. It merged with that attribute source and checked the parents. It sent only `C ^A ^H`, one
revision per line, to [pack-objects --stdout --revs](https://github.com/git/git/blob/v2.41.0/Documentation/git-pack-objects.txt#L53-L61)
and gave the pack to `unpack-objects -q` in the project. The project could read C and could not read the
blob of the local rule. No private checkout was registered.

The probe held a separate, exclusive index lock throughout. A sibling copy of the index received the
protected checkout while the reference transaction was prepared. A competing switch failed without changes.
On success the probe checked private HEAD and tracked status against C, renamed the copy over the index,
then sent `commit`, waited for `commit: ok` and exit 0, and released the lock.

| Case on both versions | Result |
| --- | --- |
| Unobstructed merge, also in separate SHA-256 and reftable repositories | Main reached C with a clean tracked checkout. |
| Competing writes to symbolic HEAD and main while prepared, with files and with reftable | Both writes failed and the original branch and tip held. |
| Incoming file over an ignored child with `-s subtree --overwrite-ignore` on main | The protected checkout named the path, abort succeeded, and the files, index entries and references stayed as they were. |
| EOF after installing the index and before sending commit | Exit 0, no commit reply, main at A, changes to `f` and `notes` staged, index lock still present. |
| Private path containing a newline | Removing it left no directory and only the original registration. |
| Separate stale linked checkout with a newline in its name and its directory already gone | `worktree list --porcelain -z` still named it, and one `worktree remove --force` removed that registration. |

The lock and the working files cannot be committed in one Git reference transaction. A stop during an
update needs a distinct report and a check of what landed before a retry. These are command probes.
The Rust host, its shutdown path and a Git 2.41 executable were not exercised in these trials.

### Reading the result from the owner's checkout

Can an update using private Git metadata preserve the owner's index, selected files and recovery reference?
Compare an ordinary direct merge in a disposable linked checkout with the prepared procedure after deleting
its private repository. Use a split index that must change its shared base and a sparse checkout with its
own selection. Reject an unreadable index, a different tree, file set or skip-worktree state, an incorrect
previous tip, or a refusal that changes the original index, files or recovery reference. Check an unfinished
cherry-pick with a clean tracked checkout. Separately change only a merge input between preparation and
application. Reject an update if that change can let a stale success replace a fresh content conflict.

The probes used Git 2.54.0 and 2.56.1 with the same `SAFE` arguments in temporary repositories.
Both versions gave the results below. These are command probes. The minimum-version checks here are
readings of Git 2.41 source.

#### Split index

With `core.splitIndex=true` and `splitIndex.maxPercentChange=0`, the private checkout reported clean
status after replacing 15 files and adding 25. After installing its index and removing the private
repository, the owner's `ls-files --stage` exited 128 for a missing shared index. Copying the old base
into the private Git directory first gave the same failure. Git 2.41 [carries the split state forward](https://github.com/git/git/blob/v2.41.0/unpack-trees.c#L1798-L1814)
and [writes the new base in the Git directory](https://github.com/git/git/blob/v2.41.0/read-cache.c#L3099-L3124).

The probe kept the pending index beside the owner's index, where [Git can find its base](https://github.com/git/git/blob/v2.41.0/read-cache.c#L2295-L2316).
The locked `rev-parse HEAD --shared-index-path` read returned the tip on the first line and a shared
index path for the split checkout. With `-c core.splitIndex=false` the private checkout [removed the split
state after reading the entries](https://github.com/git/git/blob/v2.41.0/read-cache.c#L1874-L1895).
For an originally split index, the probe then used the owner's repository with only `GIT_INDEX_FILE`
redirected to the pending copy. It ran `-c splitIndex.sharedIndexExpire=never -c core.splitIndex=true
update-index --split-index` and `diff-index --cached --quiet C --` before installation. The temporary
[expiry setting](https://github.com/git/git/blob/v2.41.0/Documentation/config/splitindex.txt#L12-L21)
kept Git from expiring old bases during this operation. A split index made with `update-index --split-index`
without a permanent configuration setting also survived.

#### Sparse checkout

In a linked checkout selecting `show`, the incoming commit added `show/new` and `hide/new`. With only
the sparse settings copied, the new tree and tracked status matched a direct merge, but `hide/new`
existed on disk and `ls-files -t` marked it `H`. The direct merge omitted the file and marked it `S`.
Git 2.41 [looks up the worktree's pattern file](https://github.com/git/git/blob/v2.41.0/dir.c#L3167-L3180)
and [skips selection when the read fails](https://github.com/git/git/blob/v2.41.0/unpack-trees.c#L1695-L1701).

The probe used `rev-parse --path-format=absolute --git-path info/sparse-checkout` in the owner's checkout.
It copied those bytes to the private Git directory before populating the checkout and kept them there
for application. The physical files, index entries, skip-worktree flags and committed tree then matched
direct Git in cone mode with a full or sparse index and in non-cone mode with a full index. Replacing
only the pattern for `show` with one for `hide` after preparation left tracked status clean. Comparing
the selection again while reserved detected the change and abort preserved the index and files.

#### Merge state

With a valid `CHERRY_PICK_HEAD` and clean tracked status the direct merge exited 128, as in
[Git 2.41's merge check](https://github.com/git/git/blob/v2.41.0/builtin/merge.c#L1393-L1411).
That check comes before Git's fast-forward path, so `merge --ff-only` refuses an unfinished cherry-pick too.
For the prepared update the probe added the following lines after `update HEAD C A` and before
`prepare`. Here A is the old main ID and ZERO is an all-zero ID of the repository's object format.

```
option no-deref
update ORIG_HEAD A
option no-deref
verify CHERRY_PICK_HEAD ZERO
```

The [verification and per-reference option](https://github.com/git/git/blob/v2.41.0/Documentation/git-update-ref.txt#L105-L112)
made preparation fail with exit 128 when the cherry-pick reference existed. Without it, competing writes
to both references failed while prepared. Aborting kept the distinct old recovery reference. Committing
gave main C and [the previous tip](https://github.com/git/git/blob/v2.41.0/Documentation/git-merge.txt#L33-L38)
A in `ORIG_HEAD`. The reference cases also ran in separate SHA-256 and reftable repositories.

#### Combined comparison and changed rules

In separate linked checkouts the work changed six selected files, added six more and added a file
outside the selection. With a forced new split base, and separately with a sparse index, removing the
private repository left the owner able to run `write-tree`, `ls-files -t --stage` and tracked status.
The index tree equalled the new commit's tree. That tree, the index entries and the physical files
matched direct Git. The shared base changed in the split case. An ignored file blocking a selected
addition in the split case and an unfinished cherry-pick in the sparse case each left the index bytes,
files, original main and recovery reference intact.

Both tips changed the same line of `f`. After preparing a union merge the probe changed only
`merge.default` to text, then in a separate case changed only the contents of the ignored local
attribute file from union to text, keeping its path and byte length. In each case the tips and
tracked status still passed. Omitting the comparison allowed the stale union result to land.
Comparing the respective input while reserved and aborting left the index bytes, files, tips and
recovery reference unchanged. A fresh direct merge then exited 1 with the content conflict in `f`.

## Moving main to a commit that is made (#1465)

The three moves of a checked-out main that were `git merge --ff-only --quiet --no-overwrite-ignore` (following a fetched
head, landing one checked commit, landing a lot) were tried on December 18, 2026 with Git 2.56.1 in temporary
repositories (`/tmp`, no owner's data), with `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_SYSTEM` off and a file `notes` that the
checkout's `info/exclude` ignored, holding `mine`. The incoming commit added `notes` holding `n`.

| Setting | Result of `merge --ff-only --quiet --no-overwrite-ignore up` |
| --- | --- |
| `branch.main.mergeOptions=-s subtree` | Exit 0, a merge commit `Merge branch 'up'` on main, `notes` now `n` |
| `pull.twohead=subtree` | Exit 0, a merge commit, `notes` now `n` |
| `branch.main.mergeOptions=-s ours`, no ignored file | Exit 0, a merge commit where a fast-forward was asked |
| `branch.main.mergeOptions=-s subtree` and `-s ort` also on the command line | Exit 0, a merge commit, `notes` now `n`: the strategies add up |
| `branch.main.mergeOptions` replaced to `-s ort` by `GIT_CONFIG_COUNT` pairs, and `-s ort` | Exit 1, `notes` kept, main kept |

Git 2.41's `builtin/merge.c` marks `ours` and `subtree` with `NO_FAST_FORWARD`, and `cmd_merge` sets the fast-forward
mode to `FF_NO` when a selected strategy has it, so `--ff-only` is not asked of the merge that follows.

With main and another branch `other` at the same commit, the checkout switched to `other`, `merge --ff-only --quiet
--no-overwrite-ignore up` exited 0, moved `other` to `up` and left `main` where it was.

With the first commit of a submodule `lib` recorded and the submodule's directory at its second commit (or holding a
changed tracked file), `git status --porcelain --untracked-files=no` printed ` M lib`, which the engine's look at
uncommitted changes took for one. `--ignore-submodules=all` printed nothing. A write by `git checkout
--quiet --no-overwrite-ignore --detach <C>`, run with `GIT_DIR` at a repository holding only the objects through
`objects/info/alternates` and `HEAD` set by `update-ref --no-deref HEAD <A>`, `GIT_WORK_TREE` at the owner's directory and
`GIT_INDEX_FILE` at a copy of the owner's index, moved the index's record of `lib` to the new commit and left the
submodule's directory and its changed file as they were. With ignored `notes` in the way it exited 1, named `notes`, and
left the files and the copy as they were; without it, it wrote the files.

The engine moves main by that update, which #1454 made for the merge it prepares ([landing](../crates/carry/src/git/local_merge/landing.rs)).

## The commit of a work's lock files in the work's worktree (#1505)

The engine put the commit of a work's lock files into the work's worktree with `git merge --ff-only <commit>` there. It
was tried on December 18, 2026 with Git 2.56.1 in temporary repositories (no owner's data), with `GIT_CONFIG_GLOBAL` and
`GIT_CONFIG_SYSTEM` off: a repository with `main`, the work's branch `work` checked out in a linked worktree, and, in
a second detached worktree of the repository, a commit on the branch's head that adds `Cargo.lock` and `dir/new`. The
settings were written to the repository's own configuration.

| Setting | Result of `merge --ff-only <commit>` in the work's worktree |
| --- | --- |
| none | Exit 0, the head is the commit, one parent |
| `branch.work.mergeOptions=-s subtree` | Exit 0, a merge commit with two parents, the worktree holds `new` and not `base`, `Cargo.lock` or `dir` |
| `pull.twohead=subtree` | The same |
| `branch.work.mergeOptions=-s ours` | Exit 0, a merge commit, the worktree holds `base` and not `Cargo.lock` or `dir`: the lock files' change was lost |
| `pull.twohead=ours` | The same |

With `Cargo.lock` ignored by the repository's `info/exclude` and holding `mine` in the worktree, the same command
overwrote it with the commit's bytes with no setting, under `-s subtree` and under `pull.twohead=subtree`; under `-s
ours` it kept `mine` and made the merge commit. The exclude file is the repository's, so the checkout the lock commands
run in reads it too, and `git add -A -- Cargo.lock` there exited 1 on the ignored path. With the rule in an untracked
`.gitignore` of the worktree alone, which ignores itself and `Cargo.lock`, the worktree's `git status --porcelain` was
empty, `git add -A -- Cargo.lock` in the other checkout exited 0, and `merge --ff-only` of the commit it made overwrote
the worktree's `Cargo.lock`: a test of this case ignores the file that way.

The update of a checked-out branch ([landing](../crates/carry/src/git/local_merge/landing.rs)) moves the work's branch
as it moves main: no merge is made, so none of these settings is read for it.
