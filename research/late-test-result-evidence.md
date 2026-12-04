# A `run_tests` result read 25 minutes after its run ended, as the records of 2026-12-03 show it

Whom it serves: the item that asked why W397's call 161 was answered late, and whoever next judges how the engine waits
for the jobs of a run that GitHub says has ended. It is kept until that wait is changed or the item is closed.

## What the records say (read through the engine's `query` tool on 2026-12-03)

1. W397 asked call 161 (run 160, commit 7618d0694) at 19:53:58 UTC. Its result was read, recorded and the call marked
   done at 20:19:29 to 20:19:30: 1,531 seconds later. Calls 164 and 194 of the same work, asked after it, were each
   done within a minute, and 14 runs of another cell asked and got further calls answered in between, so the engine's
   reads of GitHub worked throughout.
2. `held` has no row for call 161 (nor for any call of W397 in that stretch). A call the host cannot carry out for now,
   as one that meets GitHub's limit or a lost connection, is held and leaves a row, so call 161 was not held: its wait
   went on, and nothing was recorded of it.
3. The result given for call 161 (the work's `test_runs` block, version 1520) says: "10 of the 10 tests passed; 0 of
   the 1 checks passed", and lists the jobs as "lint: not complete" (job 144552772522) and "test: passed in 9 s". So
   the last read of the run's jobs, 25 minutes after the run ended, still listed lint as pending or queued: that was
   seen. The `timed_jobs` rows of the call hold only `test`, as a job that is neither passed nor failed has no time
   and no row; calls 164 and 194 of the same work, which also named lint, each have a `lint` row.
4. W419's call 19 (asked 09:49:01 UTC the same day) took 1,529 seconds, and its record also has only the `test` job.
   Whether it named lint is not in the records the agent may read.
5. The fast workflow's `too_long` in `wf-agents.toml` is 25 minutes, 1,500 seconds. Both delays are that plus about 30
   seconds. Of the calls of the fast workflow that took 1,000 to 2,400 seconds, every one but these two (all of
   2026-11-25, -26 and 12-01) has no job with a time, which is what a run that never ended leaves; these two have a
   job that passed. 47 of the 4,203 calls took over 1,400 seconds by these records. The wait for a run's jobs to end
   (`ended_jobs`) came with commit 8a41217bd on 2026-11-28.

Times are of the records' `moments`, which exist for about one place in three, so each is right to within a minute.

## What GitHub lists for that run (read from GitHub's API without a token, 2026-12-04)

`GET /repos/Ming-Research/wf-agents/actions/runs/47190058533/jobs` lists the job `lint` (144552772522) with status
`in_progress`, conclusion `failure`, `started_at` 2026-12-03T19:54:08Z and `completed_at` 2026-12-03T19:54:16Z, and
its step `Lint` with conclusion `failure`; the job `test` is `completed` with conclusion `success`, completed at
19:54:17Z. The run is `completed`. The list has not changed in the eight hours since, so it was not a list that
caught up late, and not an old answer confirmed as unchanged: every read gave the same job.

## What the code did in that stretch

The job reader (`job()` in `crates/carry/src/host/github/gh.rs`) read a job by its status first, and read `in_progress`
as not ended whatever the job's conclusion was. `wait_for` in `fast.rs` returned the run once GitHub listed it as
completed, and `ended_jobs` then read the run's jobs again until none was pending or queued, or until `too_long` had
passed since its first read; a job read as pending for good made the call wait the whole `too_long`, and the job left no
row. That is the 1,531 seconds of point 1 and the `lint: not complete` of point 3. W419's call 19 (point 4) has the
same length and the same record, so it is taken to be the same fault: not seen, as its run's jobs are not among what an
agent may read.

## What is not known

Whether GitHub also lists a job as `in_progress` or `queued` with no conclusion for good after its run completed. It has
not been seen. The wait for the jobs of a completed run to end stays for it, and its result now says the state the job
is listed in and how long after the run it was waited for.
