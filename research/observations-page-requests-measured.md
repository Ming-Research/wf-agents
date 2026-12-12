# What opening and filtering the Observations page costs

This record answers the test review of item 75. It can be removed when the request cost is measured again on a newer
implementation.

The question is whether reading the first 50 rows and the tag catalogue takes less time than reading all the rows.
Measure the catalogue and the first page separately and together, because the page starts both requests on opening.
Measure a filtered page with a cursor separately. The design needs a closer look if opening with both requests has a
median at or above the old full request's median. When the two ranges overlap, take another sample before drawing a
conclusion about elapsed time.

Run the same seeded store and HTTP route harness on main and the work's branch using fast CI. Use 3,550 observations,
the number read during research, with 3,000 from 1,500 copied run returns and 550 added directly. Use 1,000-character
bodies and include 375 tagged observations across 36 tags, 506 taken in by an item and 427 titled observations.
Time the route call through collecting its full JSON body with a monotonic clock. Keep store setup, response assertions
and JSON decoding out of the measurement. Record the body's byte count and the minimum, median and maximum times
after a warm-up. The harness measures server work and body collection in-process. Browser rendering and network
transport are outside its scope.

## Readings

The fast CI probes each warmed the store with one set of requests before taking five readings. The filtered request
asked for observations at or below O3250, with Open status and any of nine tags. The first page and the tag catalogue
ran concurrently, as the page requests them. The 50-row page and the catalogue were also timed within that pair.

| Request | Minimum (ms) | Median (ms) | Maximum (ms) | JSON bytes |
| --- | ---: | ---: | ---: | ---: |
| Main, full list | 73.570 | 74.826 | 75.876 | 4,412,503 |
| Work branch, full list as a control | 74.634 | 75.300 | 76.396 | 4,412,503 |
| First page | 11.119 | 11.390 | 11.483 | 58,720 |
| Tag catalogue | 10.083 | 10.185 | 10.362 | 1,620 |
| First page and catalogue, elapsed until both completed | 11.122 | 11.393 | 11.486 | 60,340 |
| Filtered page from O3250 | 9.092 | 9.321 | 9.580 | 62,912 |

The initial pair took 15% of the old full request's median elapsed time and sent 1.4% of its JSON bytes. Its largest
reading was below the smallest reading of the full request on main. The full-list control returned the same number
of bytes and its timing range overlapped main's. These readings cover one warm synthetic store at the size chosen
above. A different number of run returns, longer text, or more simultaneous readers can change the timings.

The probes were run on trial commits `837aa44fecb43faedf53a57d02309f154c130277` and
`a448af16f67ade04e81898d5093c0b7cbf9fec07`. Their final diagnostic printed the samples after the response assertions
passed. The probes are outside the work's branch. [Main run](https://github.com/Ming-Research/wf-agents/actions/runs/48969497671)
and [work run](https://github.com/Ming-Research/wf-agents/actions/runs/48969500008).

## How to check the cost of change history

Keep the live fixture above fixed. Compare the first observation page, an older filtered page and the tag catalogue
with no extra history and with extra changes that leave the same live titles, tags and handling status. Include tags
removed from live observations and observations that were later deleted. Run the same comparisons on the old reader
and the current-state reader. Both readers must serve the same observation and catalogue limits, cursors, filters
and JSON. In the comparison build, take the requested catalogue page from the old reader before serializing it.
Start with 1,000 extra changes and take a larger sample if the effects are too close to tell apart.

Reject the current-state reader if its query reads superseded changes or if repeated samples at the ordinary size
show slower first-page reads. At the larger history size, require the new first-page and catalogue pair to be faster
than the old pair by more than the spread in the samples. Compare with the same warm-up and collection method above.

Measure the same batch of writes with and without index maintenance, keeping setup outside the timer. Time a real
upgrade of the store with extra history, including the backup if the normal upgrade makes one, and report the whole
upgrade and the incremental time over opening the unchanged store. For each history size, subtract the added cost
of a committed batch from the elapsed time saved by one refresh of the first page and catalogue. This gives a
conservative comparison for a workload with one observation batch per refresh. Reject the proposal if the net
saving at the larger history size is zero or negative. Divide the incremental upgrade time by the positive net
saving and round up to report the number of refreshes needed to pay for the upgrade. Compare that break-even with
the installation's observed observation-page request volume over the last 30 days. If the upgrade would not pay for
itself within that volume, or the records cannot establish the comparison, give the owner the measured costs for
a decision before accepting the index.

Repeat the write comparison for a batch that adds an observation carrying two initial tags and deletes an observation
carrying one tag. Use the same live store and history sizes, alternating the write order between the two stores.
Time the entire write scope through commit and keep opening the store and checking the result outside the timer.
Subtract one such batch's extra cost from each refresh saving and apply the same net-saving criterion.

## Paired readings on the current-state reader

Fast CI ran both readers in the same process from the same store, alternating their order. Each history size had one
warm-up and nine timed pairs. The larger fixtures added 1,000 or 4,000 changes and 100 separately deleted observations
to the same 3,550 live observations. Every comparison asserted byte-for-byte equality between readers and across history
sizes for all four responses. The first observation page had 50 rows and 58,720 bytes. The first catalogue page had
24 names and 429 bytes. The filtered page had 50 rows and 62,912 bytes. The later catalogue page had 13 names and 236
bytes. [Paired CI run](https://github.com/Ming-Research/wf-agents/actions/runs/48974725893)

Each timing cell gives the minimum, median and maximum in milliseconds. The first pair is the elapsed time until both
initial responses finished. The saving is the difference within each timed pair.

| Extra edits | Request | History reader | Current-state reader | Paired saving |
| ---: | --- | ---: | ---: | ---: |
| 0 | First observations | 9.781 / 10.259 / 10.707 | 3.079 / 3.634 / 3.908 | 6.322 / 6.702 / 7.159 |
| 0 | First tags | 2.283 / 2.746 / 2.895 | 2.617 / 2.762 / 3.122 | −0.468 / −0.124 / 0.226 |
| 0 | First pair | 9.782 / 10.260 / 10.708 | 3.096 / 3.635 / 3.909 | 6.323 / 6.686 / 7.158 |
| 0 | Filtered observations | 8.449 / 9.000 / 9.476 | 2.557 / 2.718 / 2.862 | 5.825 / 6.326 / 6.731 |
| 0 | Later tags | 1.201 / 1.303 / 1.402 | 1.104 / 1.171 / 1.633 | −0.330 / 0.108 / 0.267 |
| 1,000 | First observations | 10.388 / 10.604 / 11.181 | 3.331 / 3.497 / 4.117 | 6.437 / 7.046 / 7.798 |
| 1,000 | First tags | 1.873 / 2.666 / 3.204 | 2.541 / 2.651 / 3.346 | −0.718 / −0.020 / 0.507 |
| 1,000 | First pair | 10.389 / 10.605 / 11.183 | 3.332 / 3.498 / 4.118 | 6.438 / 7.046 / 7.799 |
| 1,000 | Filtered observations | 9.252 / 9.354 / 9.852 | 2.572 / 2.642 / 3.006 | 6.254 / 6.712 / 7.118 |
| 1,000 | Later tags | 1.226 / 1.238 / 1.282 | 1.065 / 1.143 / 1.178 | 0.051 / 0.107 / 0.163 |
| 4,000 | First observations | 12.271 / 12.787 / 13.244 | 2.555 / 3.683 / 3.909 | 8.659 / 8.980 / 10.357 |
| 4,000 | First tags | 2.645 / 2.882 / 3.005 | 1.949 / 2.771 / 2.843 | −0.198 / 0.047 / 1.056 |
| 4,000 | First pair | 12.272 / 12.788 / 13.246 | 2.682 / 3.685 / 3.911 | 8.659 / 8.979 / 10.231 |
| 4,000 | Filtered observations | 10.885 / 11.494 / 12.247 | 2.697 / 2.740 / 2.748 | 8.139 / 8.754 / 9.549 |
| 4,000 | Later tags | 1.218 / 1.321 / 1.422 | 1.111 / 1.170 / 1.306 | 0.053 / 0.126 / 0.311 |

The ordinary first observation page was faster throughout the paired sample. At 4,000 extra edits, the smallest
saving for the first pair was 8.659 ms, above the sum of the two timing ranges (2.203 ms). The first catalogue timings
overlapped at all three sizes. The query plans show a covering range seek for the next tag, indexed tag and observation
lookups for the filtered page, and one exact `(observation, n)` lookup for each selected row's changed title.

The write probe committed a tag addition, a title change and tag removal in one transaction. It compared the same store
with the three observation index triggers on and off. The table subtracts one batch's median paired extra cost from
the first pair's median saving.

| Extra edits | Batch without triggers, median (ms) | Batch with triggers, median (ms) | Extra cost, paired median (ms) | Net saving per refresh (ms) |
| ---: | ---: | ---: | ---: | ---: |
| 0 | 0.542 | 0.587 | 0.037 | 6.649 |
| 1,000 | 0.548 | 0.568 | 0.016 | 7.030 |
| 4,000 | 0.581 | 0.613 | 0.020 | 8.959 |

At 1,000 extra edits, a normal store opening that ran the migration and made a backup had a median cost of 11.841 ms.
An opening with the migration already applied had a median cost of 0.742 ms. The median paired difference was
11.084 ms, giving a break-even of two refreshes at the median net saving. Combining the largest sampled upgrade
difference (15.572 ms), the smallest paired read saving (6.438 ms) and the largest extra batch cost (0.066 ms)
gives a break-even of three refreshes. Those counts apply to the measured store, including its backup.

On 2026-12-12, the installation retained request counts from 2026-12-04 10:37:49 to 2026-12-12 12:26:00 UTC. It had
804 answered observation-list GETs and five catalogue GETs. The counts group by route and method and include both the
browser and the command line. They supply no lower bound on page refreshes on their own. The production upgrade also
copies the whole store, whose backup time is outside this fixture. The measurement establishes the read and batch write
criteria and the fixture's break-even. The installation's payback remains open.

The paired probe is on trial commit `272aa7685fe8df0070ea88d8f93f48820590c938`. Its final diagnostic printed the
samples after the response, write and backup assertions passed. The trial routes are outside the work's branch.

## Adding and deleting observations in one batch

The follow-up on `2d79658a64d4b99f69e831db5b4c6a8504e54b7f` used the same 3,550 live observations, history sizes,
requests and byte-for-byte response checks. Each batch added one observation with two initial tags and deleted one
observation carrying one tag. The timer included the write scope and commit. Each store stayed open for one warm-up
and nine timed batches. The trial alternated the order of writes to the two copies, with all three maintenance
triggers enabled in one copy and disabled in the other. After timing, the history reader verified the committed
additions and deletions on both copies, and the current-state reader verified them on the copy with triggers. The
final diagnostic printed the samples after these checks passed. [Paired CI run](https://github.com/Ming-Research/wf-agents/actions/runs/49001773336)

| Extra edits | First pair without index, median (ms) | First pair with index, median (ms) | Read saving, paired median (ms) | Batch without triggers, median (ms) | Batch with triggers, median (ms) | Extra batch cost, paired min / median / max (ms) | Net saving per refresh (ms) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 11.273 | 4.252 | 6.909 | 0.039 | 0.072 | 0.020 / 0.036 / 0.154 | 6.873 |
| 1,000 | 11.563 | 3.750 | 7.613 | 0.045 | 0.079 | 0.026 / 0.039 / 0.170 | 7.574 |
| 4,000 | 13.181 | 3.760 | 9.319 | 0.058 | 0.120 | 0.026 / 0.062 / 0.236 | 9.257 |

Net savings subtract one batch's median paired extra cost from the median paired read saving. The ordinary first
observation page was faster in every pair. At 4,000 extra edits, the smallest saving for the first page and catalogue
was 8.664 ms, above the combined timing ranges of 2.497 ms. Charging the largest extra batch cost against the smallest
read saving at each size still saved 6.450, 7.349 and 8.428 ms respectively.

Applying the follow-up's 1,000-edit net savings to the earlier upgrade measurements gives two refreshes at the median
and three using the least favorable sampled costs. Those estimates apply to the test store and its backup.
