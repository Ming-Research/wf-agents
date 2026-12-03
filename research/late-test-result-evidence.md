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

## What the code did in that stretch (before the change made for item 665)

`wait_for` in `crates/carry/src/host/github/fast.rs` returned the run once GitHub listed it as completed, and then
`ended_jobs` read the run's jobs again, with the entity tag of the last answer, until none was pending or queued, or until
`too_long` had passed since its first read; then it gave the jobs as they stood. A job that was listed as pending or
queued for the whole time, with the run completed, made the call wait the whole `too_long`, and the job left no row.
This fits points 1, 3 and 4. What is inferred is why the list held lint unended: the reads in between are not in the
records.

## What is not known

Whether the jobs list read in those 25 minutes was an old answer that GitHub kept confirming as unchanged (304 on the
entity tag the engine sent), or GitHub's own list was behind. The records hold only the last read's words, the engine's
log has no times, and an agent may not reach GitHub, so which of the two it was has not been seen.
