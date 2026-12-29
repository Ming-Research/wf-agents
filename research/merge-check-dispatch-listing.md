# A merge check missed a dispatched run

O7423 reports that the Whitefoot merge check for W2179 paused while one of its workflows had already passed. The engine records and GitHub agree on the workflow, call and run. Times below are UTC on December 29, 2026.

| Time | What happened | Record |
| --- | --- | --- |
| 01:52:44 | Check 510, round 2 began on engine launch 77, built from `ed4102e495`. | `rounds`, `moments`, `launches` |
| 01:53:06 | The engine recorded its dispatch of `io-hosts.yml` for call `be64734975fd5996934917124171cdca`. GitHub created run `52428654629`. | `check_ci` at 3347, GitHub run |
| 02:12:24 | GitHub recorded the run as completed successfully, attempt 1. | GitHub run and jobs |
| 02:32:39 | The check ended with failure kind `other` and the engine paused the work because the dispatch could not be confirmed. | `returned` at 3369, `pauses` at 3370 |
| 02:33:19 | A person let the work on and round 3 began. | `pauses` at 3372, `rounds` at 3381 |
| 02:33:34 | The engine found the original run by the original call. There is no second dispatch of `io-hosts.yml` in check 510. | `check_ci` at 3386, `timed` reading 41921 |
| 02:33:46 | The merge record kept the checked commit `e446bfca05f8887696aa84a87cb8c9e21f496629`. | `merges` at 3410 |

Times for engine records come from the latest `moments` entry of W2179 at or before each record's place. [GitHub run 52428654629](https://github.com/Ming-Research/Whitefoot/actions/runs/52428654629) names the complete call in its display title and records `main` and `workflow_dispatch`. GitHub's `head_sha` is `717df2f39881b485c2bfa9920cc8d0f63daa193c`, the first parent of the checked commit. The workflow is dispatched on `main` and takes the commit it judges as an input. Filtering for the checked commit in GitHub's `head_sha` would miss this run.

A later read of the [same latest-run query](https://api.github.com/repos/Ming-Research/Whitefoot/actions/workflows/io-hosts.yml/runs?branch=main&event=workflow_dispatch&per_page=100) put the run first. A [separate time-filtered read](https://api.github.com/repos/Ming-Research/Whitefoot/actions/workflows/io-hosts.yml/runs?branch=main&event=workflow_dispatch&created=%3E%3D2026-12-29T01%3A51%3A44Z&per_page=100&page=1) found it as the only run. The cutoff is the start of check 510's second round less the engine's one-minute clock margin. The [REST API](https://docs.github.com/en/rest/actions/workflow-runs#list-workflow-runs-for-a-workflow) supports filtering by creation time. It has no dispatch-call or display-title filter. The engine can match the original call after reading the candidates.

In `crates/carry/src/host/github/fast.rs`, a wait that has just dispatched a run and has yet to see its ID uses `Seeking::Asked`. This uses the shared first page. The time-filtered read is only available to `Seeking::Earlier`, and only when its first page does not reach back far enough. PR1077 (`ac77154816`) made the deadline for an unresolved recorded dispatch pause the work. The recorded dispatch prevents a duplicate, but the deadline has no fresh lookup to recover an existing run. The records and engine log do not retain the list contents or HTTP statuses at the time of the miss. The later GitHub reads show the recovery query can identify this run, but do not establish why the original poll missed it or which lookup round 3 used.
