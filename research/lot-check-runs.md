# Which runs judged a lot and what main can read

This is evidence for #1089 and for projects that read the result of a check on a push to main.
Keep it while the host uses GitHub Actions to check the commit it lands. The readings below are from
2026-12-12. The last section is a proposed trial. It has no results yet.

## Two ways a run number can mislead

For each work, commit and full workflow in `timed`, I looked for more than one distinct `run_id`
and joined `merges` on the work and checked commit. One such commit in Whitefoot was
[`07a60c36da7fa41344f347ccd33eeef6f5dd28b8`](https://github.com/Ming-Research/Whitefoot/commit/07a60c36da7fa41344f347ccd33eeef6f5dd28b8).
The check and the merge kept that same SHA. GitHub's run and job records give the following results.

| Workflow | Engine `again` | GitHub run | GitHub attempt | Lean model and proofs | Run conclusion |
| --- | ---: | --- | ---: | --- | --- |
| proof.yml | 0 | [48045331191](https://github.com/Ming-Research/Whitefoot/actions/runs/48045331191) | 1 | failure | failure |
| proof.yml | 1 | [48045820125](https://github.com/Ming-Research/Whitefoot/actions/runs/48045820125) | 1 | success | success |

Both were dispatched on main. Both give main's old head, the first parent
`cbfc816279b21dfc6d1805de45ea11dd79826a9e`, as `head_sha`.
The [gate on the main push](https://github.com/Ming-Research/Whitefoot/actions/runs/48046708170)
has the checked SHA. Filtering by that SHA alone also found pushes to the check branch and a test branch.
The second proof run listed a `test-results` artifact with no attempt field. These readings show why
neither the dispatch ref nor the engine's count of reruns identifies what to reuse.

In the other direction, the same run in this repository had a
[failed first attempt](https://github.com/Ming-Research/wf-agents/actions/runs/46490299913/attempts/1)
and a [successful third](https://github.com/Ming-Research/wf-agents/actions/runs/46490299913/attempts/3).
I read both by the [attempt endpoint](https://docs.github.com/en/rest/actions/workflow-runs#get-a-workflow-run-attempt).
The [earlier artifact study](rerun-in-the-same-run-read.md) found that choosing by artifact ID
could give the second attempt's file. The [jobs endpoint](https://docs.github.com/en/rest/actions/workflow-jobs#list-jobs-for-a-workflow-run-attempt)
also takes an attempt. The [artifact list](https://docs.github.com/en/rest/actions/artifacts#list-workflow-run-artifacts)
is per run. A project must distinguish the attempts in what it uploads, including the inputs to a job
that combines the results.

Grouping `lot_checks` by project, outcome and whether the works contained a space gave 12 passing
rows for Whitefoot and 18 passing and 6 failing rows for wf-agents. All were for one work.
There is no live search of a lot in that sample. The [search study](lot-search-steps-measured.md)
compares the parts to run. It does not test what a workflow learns of a prefix.

## Where the choice is made

At `835441009`, `crates/carry/src/acts.rs` makes each commit from a base, a branch head and a tree.
`host::lot_verdict` receives only the commits and main. Each search step takes one commit and the part
that failed. Even a whole check can be a step. A workflow needs the ordered entries through that commit
before it runs. A result written after the check cannot supply them.

In `crates/carry/src/host/github/fast.rs`, `Full::of` picks one run per workflow. After a first check
fails then passes, `judge_first` can keep some completed runs and ask for others anew. A second full
check for time replaces the set in `judge_ran`. A named test can pass when run again even though
its full workflow failed. Only the final selection can name the runs. The verdict on the merge alone
does not establish that each workflow succeeded.

## What a publication can promise

Consider a check of tail T followed by a refusal of main's update. Publishing a separate record first
leaves a record for T. A retry has to distinguish it from any later selection for T. A GitHub
[check run](https://docs.github.com/en/rest/checks/runs#create-a-check-run) names its App but needs
Checks write access, outside the permissions in [the installation guide](../docs/installing.md).
Publishing a Git tag in a separate push has the same gap even with the right writer.

Putting the tag and main in [one atomic push](https://git-scm.com/docs/git-push) makes a refusal apply
to both. An [annotated tag](https://git-scm.com/docs/git-mktag) can point to T and carry the selection
without changing T. A reader with Contents read access can look up the exact
[reference](https://docs.github.com/en/rest/git/refs#get-a-reference) and
[tag object](https://docs.github.com/en/rest/git/tags#get-a-tag). Atomicity says nothing about when an
API reader sees them. A missing record cannot justify skipping any checks.

A tagger's name does not establish who published the tag. GitHub has
[rules for creating, updating and deleting tags](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets)
and [permits an App on the bypass list](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/creating-rulesets-for-a-repository).
The [rulesets visible for Whitefoot](https://api.github.com/repos/Ming-Research/Whitefoot/rulesets)
showed a branch ruleset for the default branch and no tag ruleset. No such protection was verified.
Each tag persists, can trigger workflows on tag pushes and can affect
[`git describe`](https://git-scm.com/docs/git-describe). Those are costs even if the push works.

## Trial to run with the installation App in an isolated repository

Can the reader of the main push identify the exact check and can the same inputs judge a prefix?
Use the same base, heads, workflow definitions, App and reader for both publication orders.
Start with one small workflow and one work. Record the dispatch inputs, run and attempt, push result,
main event, first API reads and reader decision. Compare a successful landing and a refused one.
Interrupt after publication or after the atomic push and resume from the saved verdict.
Reject the atomic proposal if the App cannot push the protected tag with main, a refused update
changes either ref, another writer can supply a record the reader accepts, or an ordinary successful
push cannot use its record. Record a late read separately from an absent record.

Then give one tail two successful runs and select the second. Repeat with the second cancelled before
upload. Repeat with two attempts of one run, only the earlier one having results. Require the reader
to name the selected pair or run the checks. Reject any reuse of the earlier file or any skip on
a missing, conflicting or unverifiable record.

Use three works with a failure introduced by the last. Have the workflows check the input against
their checkout before doing any work. Observe the full tail, the first two entries on a named
search, a search of a single workflow, and a whole check of that prefix after an inconclusive step.
Reject an incorrect boundary, a digest of another prefix, any later entry, or a different first
failing work. Keep the run links and observations here when the trial is made.
