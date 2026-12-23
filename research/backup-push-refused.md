# Why the backup repository refused the branch push

## Seen

On 2026-12-23 the first hourly step that pushed work branches (started 09:48 UTC) failed. GitHub answered
`remote rejected (Internal Server Error)` for the references of the wf-agents and Whitefoot pushes. The four smaller
projects were pushed (O6148). The push had been tried once when this was written.

Counted in the clones the same day, each project sending all references in one push:

| project | `work-*` branches | kept heads | reachable objects, `rev-list --disk-usage` | pushed |
| --- | --- | --- | --- | --- |
| Firn-wf | 47 | 19 | 17 MiB | yes |
| wf-agents | 519 | 482 | 54 MiB | no |
| Whitefoot | 750 | 699 | 1.27 GiB | no |

GitHub documents a limit of 2 GB for a push and none for the number of references in one.

## Question

Is wf-agents refused for the number of references in one push? Its size is close to that of a project that was pushed,
so size is an unlikely cause (not measured).

## Comparison, to run against the real backup repository

It needs the backup repository's credentials, which only the overseer and the owner have. Run in the wf-agents clone,
`URL` being the backup repository. It pushes only what the engine would push, to the same references.

```sh
specs() { git for-each-ref --sort=committerdate --format='%(refname)' 'refs/heads/work-*' refs/wf-agents |
  sed -e 's|^refs/heads/\(.*\)|refs/heads/\1:refs/kept/wf-agents/heads/\1|' \
      -e 's|^refs/wf-agents/\(.*\)|refs/wf-agents/\1:refs/kept/wf-agents/wf-agents/\1|'; }
git push --porcelain --no-verify "$URL" $(specs | head -50)     # first
git push --porcelain --no-verify "$URL" $(specs | tail -n +51)  # then the other references at once
```

Under zsh write `${=$(…)}` or run it with `sh`.

## Criterion

- The first succeeds and the second is refused: the number of references in one push is the cause, as far as this
  tells, since most of the objects are already there.
- Both succeed: the number is rejected as the cause at about 950 references; the refusal was passing or came from the
  objects sent at once.
- The first is refused: the number is rejected as the cause.

## Result

The overseer ran the two pushes on 2026-12-23, 10:34:53 to 10:35:31 UTC, with `--recurse-submodules=no` added, when
the clone had 1003 references to push.

| push | references | outcome |
| --- | --- | --- |
| first | the oldest 50 | succeeded, all new, about 5 s |
| second | the other 953, at once | all refused, `remote rejected (Internal Server Error)`, about 33 s |

The backup repository then held exactly 50 references of wf-agents. By the criterion above, the number of references
in one push is the cause. One thing is not separated: the second push also carried most of the objects, so the
criterion's premise that most were already there did not hold, and the effect of their size was not measured by
itself. wf-agents' whole reachable history (54 MiB) makes size unlikely. 50 references in one push is known to succeed.

## Whitefoot's first batch

The run above covers wf-agents alone, 54 MiB. Whitefoot's oldest 50 references that its main lacks carry 1.19 GiB
(`rev-list --disk-usage`; the oldest 20 carry 150 MiB, the oldest 30 525 MiB), so a batch of 50 does not split its data.

Question: can that batch be pushed as one push within the engine's 15 minute limit for a git command? Run in the
Whitefoot clone, `URL` being the backup repository; it pushes what the engine would push.

```sh
specs() { git for-each-ref --sort=committerdate --no-merged=refs/remotes/origin/main \
    --format='%(objectname) %(refname)' 'refs/heads/work-*' refs/wf-agents |
  awk '{ at[$2] = $1; order[NR] = $2 }
    END { for (i = 1; i <= NR; i++) { r = order[i]; b = r; if (sub("^refs/wf-agents/", "refs/heads/", b) && at[b] == at[r]) continue; print r } }' |
  sed -e 's|^refs/heads/\(.*\)|refs/heads/\1:refs/kept/Whitefoot/heads/\1|' \
      -e 's|^refs/wf-agents/\(.*\)|refs/wf-agents/\1:refs/kept/Whitefoot/wf-agents/\1|'; }
time git push --porcelain --no-verify --recurse-submodules=no "$URL" $(specs | head -50)
```

Criterion: it succeeds in under 15 minutes: the batches need no bound on their size. It is refused or takes longer: the
size of one push also has to be bounded, which halving a refused batch does only down to one reference.

Result: the overseer ran it on 2026-12-23, 11:00:19 to 11:02:19 UTC, when the clone had 78 such references. The push of
the oldest 50 succeeded, all new, in 2 minutes, with GitHub's large-file warnings for two files of 52.53 MB and
55.60 MB. The batches need no bound on their size. The backup repository then held 50 references of Whitefoot.
