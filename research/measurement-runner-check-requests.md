# GitHub requests for a measurement's runner check

Does checking the measurement's run after reading the machine's runners add GitHub requests? Run the same one-slice
host test on the code before and after the change. Use two busy runners, one assigned to the run, and a stopped clock
with a 1 ms fast poll and a 100 ms slow poll. Count requests to the test's GitHub API for the same one-second active
window and repeat three times. The test counts calls, including conditional job reads. It does not measure GitHub's
response time.

Reject the change if it asks for more runner lists in the same window or adds more than one job revalidation per
runner check. A runner check must replace the job read that the wait already makes at that look.

The recorded counts include admission and the final job read. The one-use probe printed the counts through the CI
test result and is outside the work's branch.

| Code | Runner lists | Job reads | All API calls |
| --- | --- | --- | --- |
| Before, CI run 49003889188 | 11, 11, 11 | 503, 502, 502 | 1022, 1020, 1020 |
| After, CI run 49003891569 | 11, 11, 11 | 503, 503, 504 | 1022, 1022, 1024 |

The median runner-list count was 11 in both runs. The median job-read count was 502 before and 503 after. At a
runner check the job revalidation replaces the usual read, which can cost one extra request if that read would
have reused its cache. The probe used the local GitHub test interface and measured neither real response times
nor the request counts of a production workflow.

The review added a requirement that a job be active on both sides of the runner read. Repeat the same probe with
the job shown as pending until completion and compare the code before and after that change. The same request
limits apply since the overlap check uses job statuses the wait already reads.

| Code | Runner lists | Job reads | All API calls |
| --- | --- | --- | --- |
| Before the overlap check, CI run 49004943352 | 11, 11, 11 | 503, 502, 503 | 1022, 1020, 1022 |
| After the overlap check, CI run 49004946759 | 11, 11, 11 | 503, 504, 503 | 1022, 1024, 1022 |

The median of each count was the same with or without the overlap check in this probe.

The first active job should make a short slice eligible for a runner check on the next fast poll. Compare request
counts before and after this change in the short-slice and queued-list tests. The short slice runs for half a slow
poll after the first jobs read that sees it active. Count the short-slice calls through completion and the queued
calls through the first runner read after dispatch. Reject a change that adds a runner listing in either test or
adds more than one workflow status read and one conditional job read in the short slice. The queued check must
use the same runner listing to determine availability and completeness, with no added API call in that check.

The counts below are `(runner lists, workflow status reads, job reads, all calls)` from the fake GitHub API.

| Scenario | Before, CI run 49005872633 | After, CI run 49005882107 |
| --- | --- | --- |
| Short slice, no workflow history | (1, 31, 29, 64) | (1, 31, 29, 64) |
| Short slice, usual duration from workflow history | (1, 5, 3, 12) | (1, 5, 4, 13) |
| Queued, unread organisation list | (1, 54, 52, 108) | (1, 54, 52, 108) |
| Queued, missing busy status | (1, 53, 51, 106) | (1, 54, 52, 108) |

With workflow history, the next fast poll adds one conditional job read and reuses the workflow status. The
queued probe with missing busy status differed by one workflow status and one job read across the full window.
The queued check makes one runner-list call in each version. Both availability and completeness on the changed
code are computed from that response without another call. These probes measured API call counts in the tests.

When the jobs list sees a short slice's active job before the workflow status does, compare the same short-slice
request counts. The change should add one runner sample and at most one status read and one conditional job read
before the slice ends. When a queued runner check is also due on that poll, both checks should use the same list.

| Short slice with a queued run status | Runner lists | Workflow status reads | Job reads | All API calls |
| --- | --- | --- | --- | --- |
| Before, CI run 49007052617 | 1 | 5 | 3 | 12 |
| After, CI run 49007212183 | 2 | 5 | 4 | 14 |

The added runner list is the interference sample the queued run status previously suppressed. Its job read
revalidates the assignments. The early poll reuses the cached workflow status in this probe.

## Local polling work while runner attribution remains open

Does retaining the active job IDs for each unresolved runner sample make later polls expensive? Compare the code
that cleared samples by runner name with the code that checks job IDs. Feed both the same fake GitHub responses. One
measurement job keeps running on the first runner. Sixteen other jobs appear active one at a time without a runner
assignment while the second runner is busy. Keep those responses unresolved, then observe ten more runner reads
with the jobs unchanged. The fixture uses a stopped clock, a 1 ms fast poll, and a 100 ms slow poll.

Time the local section of `wait_for` from just after the jobs response and note processing to just after it handles
the runner sample. Exclude API work, time waiting between polls, and test setup. Report polls with and without a
runner read separately, with the median and 95th percentile across five repetitions. Count API calls in the same
window. Investigate before accepting the change if either median rises by 50 microseconds or the number of API
calls increases. At the normal five-second fast poll, 50 microseconds per poll is ten microseconds per second for
each active wait. This is a deliberately busy fixture for the attribution code and is not a production workload.

Each repetition recorded 490 ordinary polls and 10 polls that read runners. The table gives the median of the
five repetition medians and the median of the five 95th percentiles. The probes used the CI test profile and
printed their measurements after checking the sample count and the measurement result.

| Code | Ordinary poll median / 95th percentile | Poll with runner read median / 95th percentile | Runner lists / job reads / all API calls per repetition |
| --- | --- | --- | --- |
| Match runner names, [CI run 49010296474](https://github.com/Ming-Research/wf-agents/actions/runs/49010296474) | 0.042 / 0.048 µs | 4.143 / 8.737 µs | 10 / 500 / 1010 |
| Match job IDs, [CI run 49010300361](https://github.com/Ming-Research/wf-agents/actions/runs/49010300361) | 5.125 / 5.351 µs | 10.876 / 14.384 µs | 10 / 500 / 1010 |

Matching job IDs added 5.083 µs to the ordinary-poll median and 6.733 µs to the median for polls that read runners.
Both increases were below the investigation threshold. API counts matched in all five repetitions. The probe timed
elapsed time inside the polling code using in-memory responses. It measures neither GitHub latency nor the cost
on a live measurement machine.

After a later runner read shows that a completed job's runner has gone idle, the job can no longer explain a new
busy state. Compare the polling cost before and after keeping this evidence. Repeat the five-repetition probe
above with 16 additional completed jobs that all ran on a third runner, which the probe reports idle. Include the
work of updating the previous jobs evidence in both timings, wherever the update occurs in the poll. Use the
same 50 µs investigation threshold and check that all API counts still match.

| Code | Ordinary poll median / 95th percentile | Poll with runner read median / 95th percentile | Runner lists / job reads / all API calls per repetition |
| --- | --- | --- | --- |
| Before tracking an idle runner, [CI run 49011848020](https://github.com/Ming-Research/wf-agents/actions/runs/49011848020) | 9.650 / 10.091 µs | 16.801 / 24.106 µs | 10 / 500 / 1010 |
| After tracking an idle runner, [CI run 49011845182](https://github.com/Ming-Research/wf-agents/actions/runs/49011845182) | 11.235 / 11.757 µs | 19.095 / 26.158 µs | 10 / 500 / 1010 |

The median increased by 1.585 µs on ordinary polls and by 2.294 µs on polls that read runners, both below the
investigation threshold. API counts matched in every repetition.

Does retaining known idle runners from a partial list add material work to a poll? Repeat the same probe. During
the first sixteen samples, report the third runner as busy. In the ten timed samples, report it idle and add a
fourth runner that does not say whether it is busy. Compare the same local polling times and request counts before
and after the change. Use the same 50 µs investigation threshold. The queue regression counts one runner-list
request in its queue check and one in the following interference check. Both use the same idle recording code as
the timed check. No additional request in either check is acceptable.

The five repetitions each timed 490 ordinary polls and 10 polls with a partial listing. The probes printed the
measurements after checking the sample counts and the measurement result.

| Code | Ordinary poll median / 95th percentile | Poll with partial list median / 95th percentile | Runner lists / job reads / all API calls per repetition |
| --- | --- | --- | --- |
| Before keeping idle evidence from a partial list, [CI run 49012783364](https://github.com/Ming-Research/wf-agents/actions/runs/49012783364) | 9.642 / 10.051 µs | 10.502 / 11.536 µs | 10 / 500 / 1010 |
| After keeping idle evidence from a partial list, [CI run 49013064557](https://github.com/Ming-Research/wf-agents/actions/runs/49013064557) | 10.637 / 11.053 µs | 13.904 / 24.246 µs | 10 / 500 / 1010 |

The medians increased by 0.995 µs on ordinary polls and by 3.402 µs on polls with a partial listing. Both were
below the investigation threshold. The queue regression passed its request-count assertions and confirmed runner
reuse on the later check. These timings cover local polling with the fake GitHub API.
[Queue regression](https://github.com/Ming-Research/wf-agents/actions/runs/49013061698)

## Local cost of reporting an unknown job status

Does using the flow's result words add time to parsing and rendering an unknown job status? Run the same CI probe
before and after the change. Check that both render the same lines for a missing status and an unrecognised status.
Time five batches of 1,000 pairs, with the JSON values and result words loaded before timing. Investigate a median
increase of 10 µs per pair, which would add 1 ms per 100 pairs. The probe makes no GitHub requests.

Both probes checked the two result lines, then printed their five readings through the CI test failure output.
The probe commits are outside the work's branch.

| Code | Five batch times per pair (µs) | Median (µs) |
| --- | --- | --- |
| Words in the parser, [CI run 49014839108](https://github.com/Ming-Research/wf-agents/actions/runs/49014839108) | 2.783, 2.775, 2.763, 2.851, 3.139 | 2.783 |
| Words in the flow, [CI run 49014836022](https://github.com/Ming-Research/wf-agents/actions/runs/49014836022) | 3.132, 3.286, 3.231, 3.153, 3.151 | 3.153 |

The difference between the medians was 0.370 µs per pair, below the investigation threshold.

## Local polling work when a runner assignment arrives late

Use the same fake GitHub responses before and after recording completion and idle reads separately. Repeat the
earlier polling probe five times. First accumulate sixteen unresolved samples with the third runner busy. Then
time ten complete listings with the third runner idle and the ordinary polls between them. Each response has
sixteen finished jobs assigned to the third runner, beside the jobs whose assignments are still missing. Keep the
same 50 µs investigation threshold for a median increase and check that the API call counts match.

Each repetition timed 490 ordinary polls and 10 polls that read runners. The probes checked the result and
sample counts before printing the timings through the CI test failure output. The probe commits are outside
the work's branch.

| Code | Ordinary poll median / 95th percentile | Poll with runner read median / 95th percentile | Runner lists / job reads / all API calls per repetition |
| --- | --- | --- | --- |
| Record release for jobs with known runners, [CI run 49016273667](https://github.com/Ming-Research/wf-agents/actions/runs/49016273667) | 11.365 / 11.902 µs | 18.925 / 28.081 µs | 10 / 500 / 1010 |
| Keep completion and idle reads separately, [CI run 49016277430](https://github.com/Ming-Research/wf-agents/actions/runs/49016277430) | 10.883 / 11.282 µs | 22.910 / 29.452 µs | 10 / 500 / 1010 |

The measured ordinary-poll median fell by 0.482 µs. The median for polls that read runners rose by 3.985 µs,
below the investigation threshold. The five repetitions had identical API counts before and after the change.

## Local polling work when GitHub omits a known job

Does retaining the jobs already seen for a slice make ordinary polls or runner checks materially slower? Repeat
the five-repetition probe above before and after the change, including the cost of recording each job response.
Use the same responses with sixteen finished jobs and sixteen unresolved samples to exercise both retained job
assignments and unresolved runner attribution. Investigate if either median increases by 50 µs or the number
of API calls increases.

Each repetition timed 490 ordinary polls and 10 polls with a runner read. The probes checked the result and
sample counts, then printed the timings through the CI test failure output.

| Code | Ordinary poll median / 95th percentile | Poll with runner read median / 95th percentile | Runner lists / job reads / all API calls per repetition |
| --- | --- | --- | --- |
| Use the latest jobs response, [CI run 49019512919](https://github.com/Ming-Research/wf-agents/actions/runs/49019512919) | 11.350 / 12.969 µs | 25.488 / 30.201 µs | 10 / 500 / 1010 |
| Retain jobs already seen, [CI run 49019521952](https://github.com/Ming-Research/wf-agents/actions/runs/49019521952) | 14.340 / 14.610 µs | 19.026 / 23.621 µs | 10 / 500 / 1010 |

The measured ordinary-poll median rose by 2.990 µs, below the investigation threshold. The median for polls
with a runner read was 6.462 µs lower in this comparison. The five repetitions had identical API counts before
and after the change. The probe measures local processing with the fake GitHub API.

## Local cost of resolving a sample during a queue check

Does using the queue check's job revalidation to resolve an earlier sample add material processing time?
Use the jobs response and unresolved sample from the queue-check regression. Time five batches of 1,000
copies of that operation before and after the change. Clone the initial state before starting the timer.
Investigate a median increase of 50 µs per revalidation. The regression checks that the queue check
uses one existing job revalidation followed by one runner-list request.

The queue-check regression supplied one unresolved sample and two job records. The temporary probes printed
their five batch readings through the CI test failure output after checking those inputs.

| Code | Local time per response in each batch (ns) | Median (ns) |
| --- | --- | --- |
| Record the jobs, [CI run 49020246839](https://github.com/Ming-Research/wf-agents/actions/runs/49020246839) | 202, 176, 181, 198, 184 | 184 |
| Record the jobs and resolve the sample, [CI run 49020253227](https://github.com/Ming-Research/wf-agents/actions/runs/49020253227) | 531, 480, 475, 474, 464 | 475 |

The median rose by 291 ns, below the investigation threshold. The regression passed its request-count
assertion. The timings exclude GitHub requests and cover only the local handling of the response.
