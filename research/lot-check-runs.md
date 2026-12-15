# Which runs judged a lot and what main can read

This is evidence for the ordered manifest in #1089 and for #1098, which publishes the runs a check
used. Keep it while the host uses GitHub Actions to check the commit it lands. Most readings below are
from 2026-12-12. The proposed GitHub trial has no results yet. The section
[Where the record can be published](#where-the-record-can-be-published) adds the readings of 2026-12-14.

## What a search step needs before dispatch

At `835441009`, `host::lot_verdict` knows the position to check before it asks the host to judge a
part. In `crates/carry/src/host/github/fast.rs`, both `search_named` and `search_workflows` copy
the request, while `judge_part` uses the original request for a whole check when the part gave no
answer. Give that original request the prefix, so every one of those paths gets the same boundary.
A comparison on main makes a separate request and has no lot. The fast comparison can use
`Runs::Own` just as the checked commit can, so that distinction alone cannot select the input.

### A proposed input and independent examples

Use one optional string input shared by the fast and full workflows. It holds a JSON object with
`manifest` and `sha256`. The digest covers just the compact UTF-8 encoding of the inner object,
in the field order below, without a newline. Numbers are decimal integers and Git IDs are full,
lowercase hex. The first boundary starts at `base`, each later one at the previous `commit`.
`head` is the branch tip given to the merge. A squash commit has no second parent to recover it from.

These are synthetic inputs for implementers of both ends. The base is 40 copies of `a`.
The ordered triples of work, item and head digit are (31, 71, b), (12, 52, c), (23, 63, d).
The head digit and the position digit for the made commit each repeat 40 times. At position two
the entire input value is the following single line.

```json
{"manifest":{"version":1,"base":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","works":[{"work":31,"item":71,"head":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","commit":"1111111111111111111111111111111111111111"},{"work":12,"item":52,"head":"cccccccccccccccccccccccccccccccccccccccc","commit":"2222222222222222222222222222222222222222"}],"tail":"2222222222222222222222222222222222222222"},"sha256":"99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed"}
```

I calculated these examples with Python's `json.dumps` using compact separators in the order
shown and `hashlib.sha256`, independently of the Rust writer.

| Works in the input | Tail digit | SHA-256 of the manifest |
| --- | --- | --- |
| 31 | 1 | `02423083d2caa1ef950e12c558d4a3777034c1e811723b10e747291765b06aa7` |
| 31, 12 | 2 | `99bc03033b2e830d5d43671290c759bdaed15e2566ebaf6d831de861d81f24ed` |
| 31, 12, 23 | 3 | `d095542eccc90b508a3b4880afe89d2b49502b266adf322a73aab565cfca78f7` |

The two-entry value applies equally to a named check, one selected workflow and a whole check
of the second commit. Including the third work or retaining the original digest misstates what
that checkout can contain. A project should add the optional input to its workflows on main
before declaring its name. GitHub takes the [inputs the workflow defines](https://docs.github.com/en/rest/actions/workflows#create-a-workflow-dispatch-event)
and [limits the whole input payload](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#workflow_dispatch).
An oversized request must say why it cannot run. Cutting the list would change the check.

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

## Where the record can be published

These readings are from 2026-12-14, at `b744c7cd4a`. An agent's round has no GitHub sign-in, and its git
refuses the file transport too (`GIT_ALLOW_PROTOCOL`), so neither the GitHub trial above nor a local
atomic push could be run in it. What follows was read from public pages, the code and a local repository.

- GitHub's run object gives `run_attempt`, `actor`, `triggering_actor` and `conclusion`. That was read in a
  list of runs of a public repository, run 49449167114 of `actions/checkout`, without a sign-in. The engine's
  `api::Run` (`crates/carry/src/host/github/api.rs`) keeps none of the attempt, and `gh::run` does not read it.
- The run each full workflow is judged by is decided in `Full::of` and `GitHub::judge_ran`
  (`crates/carry/src/host/github/fast.rs`). It is the run again for a red job nothing explains, or the
  first run. The run again for time replaces the whole set. A run asked for anew after a first check was
  cancelled counts too. Only the `Full` that `judge_ran` was given when it returned knows which runs judged.
- The check deletes its branch as soon as it has a verdict (`GitHub::judge` in
  `crates/carry/src/host/github.rs`). Up to then the branch is the only reference on GitHub that holds the
  tail. A record that is attached to the commit on GitHub, not pushed with it, has to be made before that.
- An annotated tag on main's head becomes what `git describe` gives. With git 2.56.1, a tag made by
  `git mktag` on the head of a local repository was the answer of `git describe`, and
  `git describe --exclude 'wf-checked/*'` found no name. The same input given to `git mktag` twice gave the
  same tag object, so a retried push carries the same tag. By git's documentation, `git fetch` also fetches
  every tag that points into the history it fetches. A plain `git clone` fetches every tag. The engine itself
  fetches with `--no-tags`. Each tag pushed to GitHub is a push event of its own, and a workflow `on: push`
  with no branch filter runs for it. wf-agents' workflows filter by branch.
- A tag lives until someone deletes it. #853 aims at about 16 works an hour in lots of up to four, which is
  about four tags an hour while the engine runs. Keeping their number down would take a further rule for
  deleting them. That rule would also have to wait until the reader of each tag has read it.
- The GitHub API reads a tag object whole, including its message, without a sign-in on a public repository.
  An example is `git/git`'s `junio-gpg-pub`, read from `/git/ref/tags/…` and then `/git/tags/{sha}`.
- GitHub's REST documentation, read on 2026-12-14, says this of check runs. Only a GitHub App can create
  one. Each check run says which App made it (`app`), and nobody else can set that field. `output.text` holds
  up to 65,535 characters. The list for a commit (`GET /repos/{owner}/{repo}/commits/{ref}/check-runs`) filters
  by `check_name` and `app_id`. A check run stays on its commit and changes no reference, so no clone or
  `git describe` sees it. Making one needs the App's Checks permission at write. `docs/installing.md` gives the
  engine's App Checks at read only.
- A commit status also names the account that made it. But a status holds only a state, a link and a
  description of up to 140 characters, so one status is needed for each run. A run the check judged red, where
  only its failed tests passed when run again, would also mark main's new head red on GitHub. Making a
  status needs the App's Commit statuses permission at write.

A record attached to the commit is true whenever it is made after a passing verdict: it names the
commit, and a commit the check did not pass never lands. A record made for a tail that never lands has no
reader, since no push to main has that head. A reader that checks every named run against GitHub's own
data needs no proof of who published the record. That data is the run's workflow, its event, the App as its
actor, the conclusion of the named attempt, and the commit and digest in its artifacts. A forged record could
only name runs that the App really dispatched on that commit and that passed.

## Cost of rechecking a lot

Does identifying the effective selection on a retry add a material cost to projects that leave the manifest input
out? Compare the base, its twin and the candidate with `test-instructions` on
`host::github::tests::lots::a_search_tried_again_dispatches_nothing_new`, using the same three-work search and
unchanged retry on both sides. Investigate a repeatable increase of more than 1% over the base outside the twin's
spread before accepting the change. The test counts engine and fixture instructions. It does not time GitHub.
For a project that opts in, inspect the dispatches and measure the instructions of the same fixture with the
manifest enabled, keeping the commits, run selection and fake responses the same. A new dispatch on an identical
retry would reject the change regardless of instruction count.

Each comparison ran six rounds on one NUC core. The medians below are millions of retired user-space instructions.
The intervals are the measurement's 95% intervals for the candidate and twin changes relative to their base.

| Candidate | Base | Twin | Candidate | Twin interval | Candidate interval |
| --- | ---: | ---: | ---: | ---: | ---: |
| Manifest omitted (`2da9f27d8`) | 112.627014 | 112.640974 | 112.761150 | −0.02% to +0.06% | −0.01% to +0.15% |
| Manifest enabled (`3f7952ddb`) | 112.658799 | 112.672683 | 115.932698 | −0.02% to +0.05% | +2.86% to +3.00% |
| Manifest enabled with case-insensitive input validation (`1c8bc5afc`) | 112.641452 | 112.640149 | 115.981932 | −0.05% to +0.04% | +2.91% to +3.01% |

The project that leaves the input out is within the 1% resolution. The opted-in fixture uses about 3.27 million
more instructions than its base before the validation fix and about 3.34 million more than `95bc02023b` after it.
The last run compares the whole change with main, so it does not isolate the cost of validation. The fixtures
check that an identical retry reuses every run. The counts include the fake host and Git processes and do not
measure a live workflow's time.
[Run without the manifest](https://github.com/Ming-Research/wf-agents/actions/runs/49003089580),
[run with the manifest](https://github.com/Ming-Research/wf-agents/actions/runs/49004112988),
[run after the validation fix](https://github.com/Ming-Research/wf-agents/actions/runs/49022671194).

## Where three lot tests spent their time

The check before the merge judges a test new to the project by the 0.2 s the declaration allows one test. Three tests
of this work took longer on the commit the merge would land: `a_search_of_the_same_prefix_uses_the_tests_that_failed_the_new_tail`
0.231, 0.258 and 0.234 s, `the_same_squash_commit_with_a_different_original_head_gets_a_new_run` 0.213, 0.239 and
0.228 s, and `a_changed_named_check_gets_a_new_comparison_on_main_and_the_same_prefix` 0.265, 0.277 and 0.254 s, in the
full workflows and in the fast workflow twice. Taking out the commits' extra git starts left the first at 0.218 s
against 0.220 s (run 49450182332 against 49449478926).

The three tests were run together by the fast workflow, as the check runs them again, with a stage clock in each
(`567452e840`, reverted). Milliseconds, one reading each, so a guide to where the time goes and not a measurement of
each stage:

| Test | Fixture's repository | First commit | Rest of the setup | Each round or step |
| --- | ---: | ---: | --- | --- |
| prefix (0.291 s) | 48 | 26 to 89 with three more commits | none | rounds 71 and 70 |
| squash (0.232 s) | not read | 27 | two landings 39 and 38, one empty commit 4 | three judged commits 21, 19 and 27 |
| named check (0.270 s) | 46 | 26 | three commits 18 | rounds 57, 69 and 42 |

The fixture's repository and first commit take about 0.07 s of any test, and each judged commit pushes a branch
(`GitHub::judge`), so a round of a lot takes 0.04 to 0.07 s. The squash test, now `the_same_commit_with_a_different_original_head_gets_a_new_run`, needs neither landing: it gives the host
the commit and the two original heads as the engine does, and the heads a squashed lot keeps are the test of
`acts::lots`. Without them it has the fixture, one commit and three judged commits. The other two keep their rounds, in
the nightly group `lot-retries` (`.config/nightly.toml`): the wrong reuse needs a prefix of two works whose failure
changes between rounds, and the retry that finds its run among two needs a third round.
[Run with the stage clocks](https://github.com/Ming-Research/wf-agents/actions/runs/49461094526).
