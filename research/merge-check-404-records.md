# A GitHub 404 during a merge check

Item #2382. This record gives the implementer and reviewers the facts from the failed check in O7619. Keep it with the recovery evidence until that evidence can cite the incident and the limits of what it shows.

## What the installation recorded

Whitefoot #2287 was W2287 and used PR1583 (`pulls`, place 746). Launch 79 ran `45ed17c3ec8779b4c286e6f8e1c41cc961a3d856`. The times below are UTC on 2026-12-29, from the latest `moments` entry at or before each place.

| Place | Time | Record |
| --- | --- | --- |
| 742 | 20:30:44 | `started`: run 129 began M5. Its `basis` names a lot of W2287 alone and main `fcc8a877e5856069edf4d7bda358d62cc9f4a8ba`. |
| 747–760 | 20:30:50–20:31:02 | `check_ci`: seven dispatches and seven receipts for `9225e9caf1e17e05b2028124d13299b496f70233`. |
| 761–766 | 20:33:32–20:38:07 | `timed` and `timed_jobs`: six readings for run 129, round 1. Every recorded job in each of the six passed. |
| 767–768 | 20:38:07 | `returned` recorded failure kind `other`. `pauses` recorded `The round failed. The cause: HTTP 404: Not Found.` |
| 769–771 | 20:38:37 | A person let the work on. Run 130 began M4 for the same work head on top of W2068 and W2017. Its `basis` still names the same main in the precheck text. |

| Workflow | GitHub run from receipt | Reading before pause | Passing jobs |
| --- | --- | --- | --- |
| `fast.yml` | 52607645424 | 44735 | 2 |
| `gate.yml` | 52607676618 | 44745 | 4 |
| `io-hosts.yml` | 52607677687 | 44746 | 3 |
| `sanitizers.yml` | 52607677797 | 44747 | 3 |
| `proof.yml` | 52607677538 | 44748 | 4 |
| `map-sanitizers.yml` | 52607678095 | 44749 | 2 |
| `design-readiness.yml` | 52607678265 | — | — |

O7619 reports that `design-readiness.yml` passed on GitHub. The engine records have its receipt and no reading for it. The missing reading leaves the failing request unknown. The records also contain no later dispatch, reading or lot verdict for this work at the time of the queries. Run 130 shows that the engine began a different check. It gives no count of workflows run again.

## What the code explains

At the launch commit, `crates/carry/src/host/github/gh.rs` builds a refusal from the HTTP status and response text. Callers such as the exact run lookup, job list and artifact list all take that path. An ordinary 404 reaches `Failed::refused`. The incident shows that the diagnostic lost the request identity. The code gives possible callers, and the record does not identify which one returned the 404 or whether a later identical read succeeded.

`crates/carry/src/held.rs` restores hosted operations by merge-check run ID. `crates/carry/src/host/github/fast.rs` forms workflow call names using that run's identity, holding it across rounds of the same run. This accounts for the scope of the existing recovery. A new M5 run would need a way to recognise eligible earlier operations. The observed M4 had other works beneath W2287, so the singleton lot's receipts alone could not justify treating that M4 as already checked.

## Recovery boundary

The research snapshot ended at start 771. A later read found that W2287's original check run 129 returned at 794 and that M5 began new runs 133, 134 and 135 at 795, 802 and 809. Their saved basis has main `c87aa719ed759a88a806526ece78ee0879f085fb` and lots containing other works, different from the original check. At this read W2287 still held no later dispatch or workflow reading of its own. An M5 start does not count as a GitHub dispatch.

The request counters in `request_routes` and `request_samples` cover incoming page requests. They cannot identify the outgoing GitHub request. O7619 gives the same bare status as pause 768.

This join checks the table above without using the order of the replies. Grouping `timed_jobs` by work and place gives 18 passes and no cut job in these six readings.

```sql
SELECT a.at, json_extract(a.operation, '$.Dispatch.workflow') AS workflow,
       json_extract(b.operation, '$.DispatchReceipt.run.id') AS id,
       t.reading, t.at, t.asking, t.base_commit
FROM check_ci a JOIN check_ci b ON a.work=b.work
 AND json_extract(a.operation, '$.Dispatch.call')=json_extract(b.operation, '$.DispatchReceipt.call')
LEFT JOIN timed t ON t.work=b.work AND t.run_id=json_extract(b.operation, '$.DispatchReceipt.run.id')
WHERE a.work=2287 AND a.run=129 AND b.run=129
ORDER BY a.at
```

The following are deductions from the records and code. No GitHub runs were started or replayed here.

* For the original check, all seven IDs are lookup targets. None proves a verdict. Only the first reading gives the base directly. The dispatch records omit the full input list and the readings omit the attempt. A recovery must establish the inputs independently and read the owned runs again. With all seven matching and successful, the expected number of new dispatches is zero. With only the first six dispatches made, the missing seventh is the only new one. Losing just its receipt would require discovery.
* For the actual precheck at 770, the two additional heads and the role differ. No original dispatch matches. A subsequent formal check has to compare its own inputs. Count a repeated reading of an ID separately from a new attempt of that ID and a new dispatch with a different ID. The stored timings alone cannot distinguish attempts.
* For a later formal run, changing just the call lookup fails to preserve the commit in general. In `crates/carry/src/acts.rs` the check passes its first round's time to `git::land`. In `crates/carry/src/git.rs` the commit uses that date. Rebuilding the original candidate requires the original dates throughout the parent chain and the same trees, parents, identity and messages. A match on the work head alone misses these differences.
* In `fast.rs`, compare `call_for` with `fast_inputs` and `full_inputs`. The call alone does not certify the runner, test stop or budget. The dispatch uses the project's main ref. The requested commit can differ from the workflow run's head. Check the workflow source and the requested commit separately.
* The exact run and job reads can return the refusal directly. The result download runs alongside the job read. Its failure without a hindrance normally becomes a result diagnostic, and an optional log failure can also stay local. A retryable result read has to reach the round before that conversion. Publication in `record.rs` follows a passing judgment and reads existing check runs before creating one. No saved request trace settles the endpoint.

## Follow-up after release

Item #2383 rechecked the engine records after W2287 ended. The original dispatch join still shows seven receipts,
six readings and 18 passing jobs. The six readings are all from `run/129/round/1`. The reading for
`design-readiness.yml` is absent. Receipt rows keep a repository and a run ID, without an attempt.

W2287 `started` and `basis` show that releasing pause 768 at 769 led to M4 run 130 at 771. Its precheck was
on top of two other works. Later formal checks were in different lots. The later dispatches were kept with the
work that owned the tail of each lot:

| W2287 verdict | Lot in order | Candidate | Where the seven dispatches and readings were kept |
| --- | --- | --- | --- |
| Run 135, failed at 813 | W2195 W2136 W2287 W2209 | `52af4863cab157ac8906eaf9df2c8494c51a48c3` | W2209 run 81, `check_ci` 582 and 588–593, `timed` 602–608 |
| Run 137, passed at 831 | W2287 W2209 W2143 W2160 W2290 | `bc62811c4bd64542945dd1690a87b23e12e247fb` | W2290 run 133, `check_ci` 890 and 896–901, `timed` 912 and 915–920 |

These are new dispatches on different candidates. The records leave repeat dispatch of the same valid candidate,
additional attempts of the original IDs and the original failing request unknown. The follow-up did not start any
GitHub workflow. Simulated recovery can use the seven original identities, with known matching inputs and attempts
supplied by the fixture. The incident's old records do not supply that evidence.

On the base that includes #2382, `Acts::give` in `crates/carry/src/acts.rs` restores the current formal run's
operations. `Stop::check_ci` in `crates/carry/src/held.rs` reads that run alone. The formal act obtains its candidate
date from `run_began`. `git::commit_tree` puts that date on the author and committer and takes the current merge
message and identity. Each candidate uses the preceding candidate as its first parent. A later check needs the
original dates for each position of a matching lot and must compare the rebuilt IDs. Reusing the last date alone
does not establish that chain.

`call_for` keeps the call stable across rounds of a run. It includes the run identity and part of what is sent to
CI. `dispatch_check`, `fast_inputs` and `full_inputs` show the separate dispatch ref and complete input list.
Changing a test stop can change the dispatched inputs while leaving the current dispatch intent identical. The
test `a_dispatch_record_distinguishes_effective_inputs` exercises that gap using the existing hosted adapter fixture.
CI run 52647963658 on `64181b7c7f2dfb28bf288ef3fbc586d30b78263d` ran that test. Its command exited 101
at the assertion that the two intents must differ. Both dispatches reached the receipt path, and both saved intents
contained the same workflow, call, candidate, discovery limit and runner.

## Search regression

The GitHub search test passed in CI 52628274305 with the worktree fixture. The smaller commit-tree fixture added in
`5c5cf38fc5` omitted `refs/remotes/origin/main`. In CI 52629707561 the search stopped before dispatching its probes, but
the test joined it with an injector still waiting for both probes. The join reported only the deadline. CI 52633623663
ran the fixture with the search's early result exposed and reported that Git could not read the range starting at
`refs/remotes/origin/main`. Adding that ref made the same diagnostic fixture pass in CI 52634115219.

The repository keeps the faster test at the lot search boundary. It supplies a classified 404 to the required step,
holds a sibling's wait open and checks that the sibling releases without cancelling its run. With the retry notification
disabled it failed at the wait assertion in CI 52633628112. The GitHub judgment test holds a workflow or an optional
log open while a simulated API 404 reaches the candidate's retry path. The scripted ZIP test separately uses the
command adapter itself. These tests check interruption without relying on real GitHub runs.
