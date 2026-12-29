# Time before the search of a failed lot

Whitefoot's December 29, 2026 check of `30dcf2953d61` ran as W1976 run 135, round 1, on launch 77
(`ed4102e495`). The times below are UTC. Job times come from `timed_jobs` joined to `timed`.
Engine times come from the latest `moments` row at or before each `check_ci`, `timed` or `lot_checks` row.

| Time | Event | Record |
|---|---|---|
| 09:08:31 | The same test passed on the lot's base `3f4080ed4045`. | W2174, reading 42965, GitHub run 52487414121 |
| 09:17:24 | Gate unit 2 of 5 ended red. | GitHub run 52488237966 |
| 09:19:43 | The gate summary job ended red. | GitHub run 52488237966 |
| 09:19:51 | The engine dispatched a named rerun on the lot's last commit. | W1976 at 938, GitHub run 52489885453 |
| 09:23:26 | The rerun's test job ended red on the same test. | GitHub run 52489885453 |
| 09:26:16 | The rerun's results job ended, after 165 s queued and 5 s running. | GitHub run 52489885453 |
| 09:26:20 | The engine kept the rerun's result. No new run on main appears in this round. | W1976 at 940 |
| 09:26:22–09:26:43 | The engine requested cancellation of the tail proof run, then recorded the full results. | W1976 at 941–948, proof run 52488238230 |
| 09:26:46–09:26:56 | The engine requested and got replies for cancellation of five earlier proof runs. | W1976 at 949–958 |
| 09:26:59 | The engine recorded the first search dispatch. The first search job was created at 09:27:02. | W1976 at 959, GitHub run 52491056130 |
| 09:31:22 | The verdict named W2060 as the first failing work. | W1976 at 974 |

The test was `semantic::tests::place_sets::each_place_of_a_set_is_reached_as_the_listed_places_are`, matched by
`timed_tests` and `tests_ever_reported`. The engine had a pass available on the exact base. The code checks
its known results on that commit before asking for a new main run, but the records do not identify which
in-memory result supplied the comparison. Job end times do not show when a usable test report became available.

The summary ended 436 s before the first recorded search dispatch. Of those, 389 s elapsed between dispatching
the named rerun and recording its result, and 39 s from that record to the first search dispatch. These intervals
locate where to look. They do not measure how much a different schedule would save.

The five search runs used 1,055 s of GitHub runner time in total, summed from their recorded jobs. Moving
all five earlier would put their jobs beside the named rerun and proof jobs. Their costs and start times under
that schedule are unknown. Of the ten latest Whitefoot failed multi-commit lots with search steps in the
initial sample, nine have a recorded failed or cut-off full run or a recorded search run for their tail's
check. Eight of those nine searched with proof workflows. Six of the eight already had a search job created
before the tail proof run's last recorded job ended. Use a broader sample including passing and held checks to judge
how often early dispatch would run for nothing.

Launch 77 already contained #2022 and #2055. Launch 78 installed #2319 (`561fb4b322`) at 12:34:23 UTC.
The queried records then contained no Whitefoot tail verdict from launch 78. The run in this table confirms
the wait before #2319. The new receipt path can avoid waiting for run discovery. It leaves the requirement
to confirm the failure and the order of cancellation and search in `lot_verdict` in place.

## Comparison to make

Use the latest 100 Whitefoot multi-work tail verdicts available at the query, including passes and holds.
Compare the recorded order with starting search during requests to cancel unrelated earlier runs, and
with asking for the initial failed selection during confirmation. Count only time before a verdict that
can overlap useful search work. Give upper bounds where readiness or queue order is unknown. Count extra
runs on discarded selections, runner seconds and simultaneous jobs where readings allow. Charge nothing
twice for matching runs already started. Reject an overlap with no identifiable wait removed, or where
added runner contention or discarded work leaves no defensible net saving. Require unchanged confirmation,
recovery and attribution in every case.

## Replay on December 29

Take the last 100 Whitefoot rows of `lot_checks` through W2176 run 185 (moment 1798547354314),
ordered by verdict moment. Require multiple works, the reporting work last and its commit equal to
`judged`. Exclude passes with search steps, which report only a passing prefix. This matters for
W2204 run 257, whose green rerun belongs to a prefix. The sample starts December 24 at 08:48:30 UTC
and ends December 29 at 12:29:14, before launch 78. There are 54 passes, 46 failures and no holds.
Match `timed` by work and check run across rounds. Count each verdict once by its distinct search
workflows. Of the failures, 35 used proof alone, 3 proof with other full workflows and 8 fast alone.
Only 17 checks have `check_ci` operations, 12 of them failed. Of these 12 only W1976 searched with
fast. The other 11 searched with proof alone. Do not project today's dispatch or cancellation order
onto older checks.

### After confirmation

In W1976 the tail cancellation request took 450 ms to get a reply. The last cut-off proof jobs
ended at 09:26:39. The first full reading followed at 09:26:42 and the last at 09:26:43.
The records cannot separate polling from downloading, processing and writing results. The reply
alone does not tell whether a run finished normally. Keep this part intact.

The five unrelated earlier runs have distinct IDs. From first intent to last reply took 10.248 s.
The five intent-to-reply times in ms were 423, 487, 460, 486 and 485. The intervening gaps were
2098, 1870, 1885 and 2054 ms. These include work between requests, with no separate lookup times.
The first search intent followed the last reply by 2.520 s. The last full reading to first search
intent was 15.897 s. Starting search alongside all cleanup could hide that interval at most,
including preparation, if there were no contention. Search could change or delete step branches
while cleanup still looks for runs. Cleanup uses calls and IDs, not those refs, and fallback full
checks have their own calls. But both paths must drain even on error. A stop after search finishes
while cleanup is outstanding would need the probe runs kept through that join. The search now
transfers them to the round on a stop when the judgments drain. Search could also compete for
runners while the unrelated cancellations are still being sent.

Instead handle each unrelated call concurrently, keeping the join before search. In
`host/github/fast.rs`, `cancel_one` starts with zero freshness tolerance. Even for a saved ID,
`runs_for` in cleanup mode first requests the workflow listing on the project's main branch.
In `host/github/looks.rs`, `Looks::runs` holds the lock for that workflow and branch across the
API call. Zero tolerance forces a fresh request. All five proof list reads remain serial.
The lock is released before the cancellation intent and POST, so the next read can overlap
the preceding cancellation. Sharing one listing would reduce requests but could miss a run
that only appears in a later look. No separate lookup durations establish the benefit of
changing freshness, missing-run handling and recovery.

Replay the first lookup unchanged. Charge all four gaps serially and start each gap when
the preceding intent is recorded. This assumes the gap is independent of the preceding reply.
Each gap exceeds that reply time. Only the final 485 ms remains after the gaps, giving
7,907 + 485 = 8,392 ms from first intent to last reply instead of 10,248 ms. The model saves
1,856 ms, the first four intent-to-reply spans. It has at most one listing and one cancellation
in flight together. The implementation allows up to five concurrent cleanup futures here,
with one list read at a time. Neither the work inside each gap nor the overlap actually
available is recorded. If all gaps depend on the preceding reply the saving is zero.
API contention or rate limits could make it negative. This is a small opportunity on one
observed check, with unchanged request count for the same visible runs and no new CI work.
The model moves the same searches earlier without changing runner seconds. It does not
measure throughput or predict how often this occurs after launch 78.

### During confirmation

For each fast search with a fast tail reading, compare the time from its first rerun job creation
to the rerun reading with first search job creation to last fast search reading. Use the lesser
as overlap at fixed durations, excluding dispatch setup and later full checks. Shift the search
jobs together to start at rerun job creation. Count simultaneous fast jobs on half-open runner
intervals from creation plus queue time for the recorded duration. Keep old search widths,
including the older sequential searches. This is optimistic even where all selections match.

| Work and run | Rerun s | Search s | Possible overlap s | Search runner s | Peak fast jobs, recorded to shifted |
|---|---:|---:|---:|---:|---:|
| 1944 / 102 | 67.574 | 74.482 | 67.574 | 58 | 1 to 2 |
| 1848 / 223 | 114.729 | 276.319 | 114.729 | 246 | 1 to 2 |
| 1870 / 87 | 109.926 | 234.659 | 109.926 | 203 | 1 to 2 |
| 2040 / 61 | 63.396 | 69.839 | 63.396 | 145 | 3 to 4 |
| 1839 / 478 | 65.535 | 79.762 | 65.535 | 134 | 3 to 4 |
| 779 / 105 | 115.465 | 142.061 | 115.465 | 323 | 3 to 4 |
| 1976 / 135 | 385.904 | 259.471 | 259.471 | 1055 | 5 to 6 |

The sum of the lesser spans is 796.096 s. W2052 run 54 has no matching fast tail reading.
This is not a forecast. For example W2040 and W1839 report successful rerun jobs but no
test rows for them, so a matching selection cannot be inferred from job status. In W1976
test 28115 alone failed gate and the rerun and was the only test read on all five search
commits. Moving those jobs 427 s earlier raises peak recorded jobs of this check from rerun
creation onward from 9 to 14. Moving them 1.856 s earlier leaves it at 9. Neither count
includes unrecorded earlier jobs or other checks. The rerun already waited 165 s for a runner
for results. The records give no queue order for the shifted jobs.

Five passing checks had a red job. W2214 run 33 failed test 27286 then passed it. Even just
one earlier commit would get a wasted run (78 runner seconds using its tail rerun as proxy).
For full workflow retries W1964 run 138, W1942 run 205 and W2115 run 286, launching on every
earlier commit would add 3, 3 and 2 discarded runs respectively, costing an estimated
3 × 491 + 3 × 210 + 2 × 3407 runner seconds at their tail retry costs. W2176 run 185
already dispatched proof on the earlier commits. No extra starts are needed for those.
These proxies assume completion, not early cancellation. No held example measures main red.

The engine already pushes the earlier refs together for declared early workflows. Moving
the search's own ref update before confirmation would need to handle a late early push,
an abandoned search and a changed selection. No separate reading shows a saving from that
update. A speculative run would need the same work and check, prefix commit, manifest,
workflow, run kind, retry and selection. A smaller confirmed selection or a change to
whole checks cannot use an arbitrary earlier result. Keep the current reuse and confirmation
rules. The replay does not establish a net saving for adding speculative runs.
