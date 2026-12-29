# Starting the remaining checks on one earlier commit

This is the comparison for #2335. Keep it until a replay with more complete run records replaces it.

## Question and rule for the comparison

Does starting the missing checks on one likely prefix shorten the time Whitefoot holds the merge turn?
Use recent consecutive lots with early runs, including passing lots. Compare the recorded order with
starting once on the first adjacent pair of a passing earlier workflow and a failing one after it.
Compare waiting for both workflow results with taking the first failed job on the right while still
requiring a pass on the left. Use only results available at the time. Keep the formal verdict, search,
eligibility to land, retries and required checks fixed in all cases.

Credit only time on the critical path of an actual matching completion. Cap the saving at the overlap
with its remaining checks. Charge unmatched starts as extra jobs and runner minutes, including changed
answers and flakes. Compare recorded queues with contention that delays formal jobs. Bound missing
runs and unknown read times separately. Reject a trigger if the evidence cannot show a positive net
saving after discovery, dispatch and plausible queue delays, or if it needs a change to formal judgment.
Prefer the simpler signal if the other has no demonstrated additional benefit.

## Replay on December 29, 2026

Take consecutive Whitefoot lots of at least two works from W2243 run 68 through W2176
run 185, after launch 76 (which includes #2264). Exclude singletons, which have no earlier
commit, and count a passed prefix inside its original lot. This is an estimate for those
lots only. Times below are UTC seconds less 1798400000. For each lot take the first job
creation through the last job end, including search, retries and completion, once.
The spans sum to 31,826 s. They omit the final read and merge. This is a proxy for time
holding the turn, not a measure of hourly throughput.

| Tail work/run | Span | Earlier Proof results | Tail result | Completion work/run |
|---|---|---|---|---|
| 2243/68 | 77155–79622 | pass | pass | |
| 2162/312 | 79674–82433 | all pass | last fails | 2260/32 |
| 2225/269 | 82489–85117 | pass | last fails | 2183/160 |
| 2233/159 | 85165–87833 | all fail | first fails | |
| 2162/366 | 87886–90560 | pass then four failures | second fails | 2247/197 |
| 2229/175 | 90617–94798 | third passes after tail ends | fourth fails | 2244/76 |
| 2162/386 | 94855–97695 | cancelled | pass | |
| 2229/197 | 99823–101342 | both pass | pass | |
| 2242/168 | 120512–122163 | both pass | pass | |
| 1976/135 | 135373–136677 | all cancelled | fast search, third fails | |
| 2060/134 | 139875–143140 | two pass then three failures | third fails | 2085/103 |
| 2176/185 | 143455–147325 | all pass | pass on retry | |

Reproduce from lot_checks for the tail (commit_id = judged), matching works to items
by item number and filtering on project. Read the prefix rows by work and run above.
For timed, take asking run/R/round/1 (round/2 for 2229/197), source first, full or
search, joining timed_jobs on work and at. Take min(created_at) and
max(created_at + queued_millis + millis), in ms. Use run_id to identify the same Proof
read again in completion. Use the latest moments.place at or before each record's at
within its work for engine times. Cross-check check_ci Dispatch calls against GitHub
Actions workflow runs for proof.yml by creation time and call in display_title.
For the lots without Proof search, the earlier run IDs in table order were:

- 52342438353
- 52393620995
- 52406749476, 52406756561
- 52453243383, 52453249670
- 52488239556, 52488248229, 52488256642, 52488264810, 52488272990
- 52510245643, 52510252169, 52510259892, 52510266877, 52510273660

The jobs endpoint showed no failed job in those multi-prefix lots, including the five
cancelled runs of 1976/135. Neither two-work lot can form an earlier pair. The last
lot's tail failed (52510245578) and passed on retry (52520142959). Taking a failed
tail attempt as the right side would risk a wasted start. In 2229/175 the left run
52381785112 ended at 94296, after the tail at 93015. Starting in search instead
would have only 19 s until the first remaining job at 94315.

## Two opportunities

Require all named earlier workflows to pass through the candidate and one to fail
on its immediate successor before the tail. Whitefoot named only Proof. Use the
first complete pair while the tail is running, once. GitHub updated_at for the
completed runs is a proxy for the signal, not a guarantee of visibility in a listing.

| Lot | Left and right run IDs | Left pass | Right failure | First failed job | Both listed by engine by | Remaining jobs | Jobs / runner seconds |
|---|---|---|---|---|---|---|---|
| 2162/366 | 52373901352, 52373909059 | 89526 | 89574 | 89238 | 90298 | 90320–90560 | 16 / 446 |
| 2060/134 | 52500520654, 52500527624 | 142321 | 142162 | 141405 | 142653 | 142680–143140 | 26 / 2922 |

The last job of 52500527624 ended at 142161. The engine recorded the tail Proof at
142646.386, listed the pair at 142650.943 and 142652.396, kept their results at
142657.337 and 142667.996, and recorded failure at 142671.010. The prefix asked for
fast at 142678.076 and gate at 142690.120, passed at 143148.171 and recorded its
merge at 143205.975. The existing listing times leave almost no room. No record
shows exactly when an earlier list would first have contained both conclusions.

A failed job buys at most 48 s earlier notice in the first case, already fully
overlapped, and none in the second. It needs job reads and can change on retry.
Use completed workflows only. Both candidates matched, so the replay moves 42 jobs
(56.1 runner minutes) and adds zero. A changed failure position, a later pass, an
ineligible completion or a mismatched request can waste a start. The five observed
remaining sets cost 16–36 jobs and 446–5590 runner seconds each (others were 36/5269,
26/3061 and 36/5590). This is a scale for one miss, not a maximum. Give a miss no
credit, including a speculative failure that cannot be used. A real prefix gate
failed in the earlier 2204/257 check and 2235/94 needed a second gate run.
Leave all reruns and decisions to formal completion.

For each hit, shift the remaining set together. Credit the smaller of its span and
the positive part of (first creation minus signal minus discovery and start delay).
At zero delay this gives 240 + 359 = 599 s. At an assumed 60 s discovery and 30 s
to start (the two observed fast-to-gate dispatch gaps were 11 and 12 s), charge
another 4 s of queue delay and 30 s per hit for handoff and reading. Net is
240 + 265 - 60 = 445 s, 1.4% of these spans. Leaving fast until formal completion
caps the first saving at 135 s and the second at 357 s, from fast ending at 90425
and 142783. A cached listing that misses both pairs gives no saving.

In Whitefoot's recorded GitHub job rows, the windows at 89573–90568 and
142320–143148 contain 101 and 151 rows respectively. Mean wait was 2.63 s in
each and maximum 4 s. For the comparison outside those windows, join
`timed_jobs.work` to `works.number` and `works.item` to `items.number`.
Keep `items.project = 'Whitefoot'` and `timed_jobs.machine = 'github'`. Use
`created_at` in milliseconds. Include `[77100, 147355)` and exclude
`[89573, 90569)` and `[142320, 143149)` after converting the listed seconds
to milliseconds with the UTC offset above. Of 10,128 non-null
`queued_millis` readings, 154 exceeded 60,000 ms and the maximum was
269,000 ms. Four rows lacked a queue time. These counts retain repeated
readings and omit unread runs. They cannot establish spare capacity. With 269 s extra
queue instead of 4, net falls to 180 s. A further 269 s delay to a formal job
on the critical path would make that a loss of 89 s. Neither opportunity shows
that pressure. One miss costing that delay against the ordinary estimate leaves
176 s. This sensitivity is not a forecast of queue order or of how often misses
will occur.

The observed windows support trying one candidate using listings the tail already
reads. They do not justify polling jobs or starting on every commit. The 0.8% in
`research/lot-prefix-checks-replayed.md` starts at search time on a different sample.
Check actual discovery, extra jobs, refusals and queues again after installation.
