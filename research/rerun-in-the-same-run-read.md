# What a rerun of failed jobs in the same GitHub run leaves to read, read on 2026-12-07

Whom it serves: the work that makes the check before a merge run again a red job that reported no failed test of its
own (#846), the batch merge that finds which work of a batch is red (#845), and the work that runs again only the job that
sums up the others, in its own run (#1304). It is kept while the check runs a red workflow again, and is rewritten if the
engine starts to rerun any other job in the same run of GitHub.

## The question

When a job of a full workflow is red and reported no failed test of its own, can the engine have GitHub rerun only the
red jobs in the same run, and read that run again as it reads a first run: its jobs, and its JUnit results from the
artifact the project declares? This was read, not tested against a criterion written in advance: it is exploratory.

## What was read

- The jobs and artifacts of two runs of `ci.yml` in this repository that a person had rerun by hand before, through
  GitHub's REST API with no token (the repository is public). No run was started or rerun for this.
- The 300 latest artifacts of the repository, listed the same way at about 05:32 UTC on 2026-12-08.
- The source of `gh` 2.105.0, the version on the engine's machine (`pkg/cmd/run/download/download.go` and
  `pkg/cmd/run/shared/artifacts.go`), of `actions/upload-artifact` at the commit `ci.yml` pins
  (`cf430e030ddbb5b0abf93d22962f4752f3646cd9`, v7.0.2, `src/merge/merge-artifacts.ts`), and of
  `packages/artifact/src/internal/find/list-artifacts.ts` on the main branch of `actions/toolkit` (upload-artifact
  v7.0.2 locks `@actions/artifact` 6.3.1, whose file was not found by its tag, so that its sorting is the same as main's
  is inferred).
- The engine's records of the full checks' jobs since 2026-12-05 00:00 UTC (the query is at the end).

## What GitHub keeps of a rerun

Run 46490299913 (`ci.yml`, a pull request's run) had three attempts. In the first, `page tests` failed and `check`,
which needs every other job, failed with it. The second and third attempts reran only those two: every other job of
those attempts keeps the first attempt's start and end, under a new job id.

| Attempt | `page tests` | `check` | Other jobs |
|---|---|---|---|
| 1 | failure | failure | success |
| 2 | failure (rerun, 19:02:55 to 19:05:05) | failure (rerun) | the first attempt's, carried over |
| 3 | success (rerun, 19:05:56 to 19:07:30) | success (rerun) | the first attempt's, carried over |

- `GET /actions/runs/{id}` gives the latest attempt: `run_attempt` 3, `run_started_at` 19:05:50 (the third attempt's
  start, not the first's), conclusion `success`.
- `GET /actions/runs/{id}/jobs` gives the latest attempt's nine jobs (its default `filter=latest`), each marked
  `run_attempt` 3; `filter=all` gives all 27, and `/attempts/1/jobs` the first attempt's nine.
- The rerun uploaded artifacts of names the first attempt had used, and GitHub kept each one beside the others: no
  upload failed for a name already taken. The run holds three artifacts named `junit-page-tests` and three named
  `test-results`.

| Name | Created (UTC) | Id | Bytes | Attempt, by the time |
|---|---|---|---|---|
| `junit-page-tests` | 19:02:13 | 15412052040 | 47,834 | 1 (failed) |
| `junit-page-tests` | 19:05:02 | 15413220183 | 48,023 | 2 (failed) |
| `junit-page-tests` | 19:07:27 | 15412677410 | 47,678 | 3 (passed) |
| `test-results` | 19:02:26 | 15412526623 | 174,171 | 1 |
| `test-results` | 19:05:13 | 15412666838 | 174,360 | 2 |
| `test-results` | 19:07:41 | 15412452685 | 174,360 | 3 |

An artifact names no attempt: it has an id, a name, its size, a digest and when it was made, and the run's id.

Run 46817630932 had all its jobs run again in its second attempt; it holds one artifact of each name, so a rerun of
every job was not seen to keep the first attempt's artifacts. Why is not known: most of the first attempt's jobs were
cancelled, and whether its `tree` job uploaded its results then is not known.

## How the newest of a name is chosen, and why it is not the newest

- `gh run download <run> -p <name>`, as the engine read a run's results then (it now lists the artifacts itself and
  downloads by id, of each name the one made last), lists the run's artifacts in the order the
  API gives them and keeps the first of each name (`download.go`, lines 155 to 169: `selectedNames.Contains`).
- The `merge` action that `check` runs to make `test-results` lists the run's artifacts with `latest: true`, and the
  toolkit keeps, of each name, the one with the highest id (`list-artifacts.ts`, `filterLatest`:
  `artifacts.sort((a, b) => b.id - a.id)`).
- The API lists a run's artifacts, and the repository's, by id, highest first: so it does in both runs above and in the
  300 latest artifacts of the repository.
- Ids do not follow the time an artifact was made. Of the 300 latest artifacts (made 04:15 to 05:31 UTC on
  2026-12-08), ordered by when each was made, 292 pairs next to each other were made in different seconds, and in 146
  of them the later one has the smaller id. In run 46490299913 the three `test-results` were made by the attempts 1,
  2 and 3 in that order; from the highest id down they are the second's, the first's and the third's.

So in run 46490299913, `gh run download -p test-results` takes the second attempt's `test-results`, in which the page
tests failed, though the third attempt passed. The third attempt's own `check` took, of the three `junit-page-tests`,
the one of the highest id, the second attempt's: its `test-results` has the same size to the byte as the second
attempt's, 174,360, while the page tests it would have merged differ by 345 bytes (inferred from the sizes; the
artifacts and the job's log need a token to download and were not read).

For any workflow that merges its jobs' results into the artifact the engine reads, as `ci.yml` does, the results of a
rerun in the same run cannot be read for certain, whatever the engine does: the merged artifact itself may hold an
earlier attempt's results. Taking, of each name, the artifact made last would hold only for a workflow that does not
merge.

## What running the red workflow again costs, against rerunning its red job

For each full run since 2026-12-05 00:00 UTC that had a red job, the engine's records give the run's whole time, from
its first job's start to its last job's end, and the longest red job's own time. The difference is about how much
longer a new run of the whole workflow holds the check than a rerun of the red job alone would, before the job that
sums the others up and any wait for a runner.

| Project, workflow | Red job (its failed step) | Red job, s | Whole run, s | Difference, s |
|---|---|---|---|---|
| Whitefoot, `gate.yml` | `static` (Hold every stage to its time budget), 6 runs; once with no step kept | 70 to 135 | 403 to 448 | 268 to 353 |
| Whitefoot, `gate.yml` | `corpus rest`, 9 runs | 252 to 352 | 371 to 474 | 45 to 195 |
| Whitefoot, `gate.yml` | `unit 2 of 4`, `unit 4 of 4`, `corpus walk` | 169 to 484 | 360 to 548 | 64 to 214 |
| Whitefoot, `proof.yml` | `Lean model and proofs`, 9 runs | 27 to 148 | 56 to 187 | 28 to 40 |
| Whitefoot, `sanitizers.yml` | `asan programs`, `tsan programs`, 7 runs | 349 to 499 | 380 to 526 | 17 to 31 |
| Whitefoot, `sanitizers.yml` | `asan conformance 2/3`, 1 run | 21 | 486 | 465 |
| Whitefoot, `io-hosts.yml` | `completion-windows`, 2 runs | 117, 477 | 232, 503 | 115, 26 |
| wf-agents, `ci.yml` | `test` and `check`, 11 runs | 20 to 68 | 57 to 900 | 31 to 880 |

These runs are every red one, not only those whose red job reported no failed test: the records do not keep which job
a test belongs to. The figure of 880 s is one run whose jobs waited long for a runner.

```sql
WITH runs AS (SELECT t.work, t.at, i.project, t.workflow FROM timed t JOIN works w ON w.number = t.work
  JOIN items i ON i.number = w.item WHERE t.source = 'full' AND t.work IS NOT NULL)
SELECT r.project, r.workflow, r.work,
  (max(tj.created_at + tj.queued_millis + tj.millis) - min(tj.created_at + tj.queued_millis)) / 1000 AS wall_s,
  max(CASE WHEN tj.passed = 0 THEN tj.millis END) / 1000 AS red_max_s,
  group_concat(CASE WHEN tj.passed = 0 THEN substr(tj.name, 1, 30) || ' @' || coalesce(tj.failed_step, '-') END, ' | ')
FROM runs r JOIN timed_jobs tj ON tj.work = r.work AND tj.at = r.at GROUP BY r.work, r.at
HAVING sum(tj.passed = 0) > 0 AND min(tj.created_at) > 1796428800000 ORDER BY min(tj.created_at) DESC LIMIT 50
```

## What is not read

- What GitHub answers to `POST /repos/{owner}/{repo}/actions/runs/{run_id}/rerun-failed-jobs` while the run is still
  going, and whether the engine's App may call it: no call was made, and the App's token is not on the machine that
  read this. GitHub's page for the call lists only the answer 201 and says nothing of a run in progress or of
  artifacts.
- The contents of the merged artifacts: that the third attempt's `test-results` holds the second attempt's page tests
  is inferred from the sizes above, and follows from the toolkit's choice by id.
- Whether an artifact's attempt can be told in general. In run 46490299913 every artifact an attempt made has the same
  `expires_at`, 90 days after about when that attempt began (18:59:32, 19:02:53 and 19:05:54 on 2027-02-28), so there
  the expiry tells the attempt; one run is no rule. It would not mend a merged artifact whose content is an earlier
  attempt's.

## What the engine does with it (#1304)

Where the job that sums up the others (a job of the workflow that needs every other job) is the only job that did not
pass, and every other job passed or was skipped, the engine asks GitHub to run that job again in its run
(`POST /repos/{owner}/{repo}/actions/jobs/{job_id}/rerun`, which needs the App's Actions write permission, the one it
dispatches with; docs.github.com, "REST API endpoints for workflow runs", read on 2026-12-15) and reads the run at its
next attempt. Any other red that nothing explains still runs the whole workflow again.

The hazard above does not meet this rerun: only the job that sums up the others runs again, so each artifact of the
other jobs has the one attempt that made it and no name is held twice by them. The artifact the summing job makes (the
declared results) is made from those artifacts, which the rerun does not change, so the same files are in it whichever
attempt made it, and an artifact of that name the first attempt made before it ended would hold the same files. That
the same files are in it is inferred from this document's readings of the merge action and of the first attempt's jobs
being carried over, not read from a run.

Not read: what GitHub answers to a rerun of a job that ended cancelled or timed out, and when it lists the next attempt.
The engine does not assume either: it waits for the run to show the next attempt, looks at the run once more where
GitHub refuses, and fails the round with GitHub's words where the run shows none.
