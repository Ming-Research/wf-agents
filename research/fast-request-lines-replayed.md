# What the lines of a project's fast requests say of the requests the engine recorded

Whom it serves: decision `a-ci-machines-load-is-judged-from-the-engines-own-waits-and-jobs`, whose choice to judge a
project's fast requests by its own history rests on it, and whoever next changes how a slow request or hour is judged. It
is kept until a later replay of the same rule replaces it.

Each claim says how it is known: (read) from the engine's own records on 7 December 2026 by the query given; (computed) by
the rule worked out from the same rows by a separate script, not by the engine's code. Times are UTC. The numbers are that
day's data, not a measurement of the rule over a long time.

## The question

The engine records every fast request, but said nothing when Whitefoot's fast check went from 43 requests with a mean wait
of 2.3 s on 4 December to 836 requests with a mean wait of 33 s on 7 December (read, `timed_jobs`). The rule that now says
it judges each request's run time against the project's earlier requests, and each hour's job seconds on a machine
against its earlier hours. When would it have said so on the recorded requests, and how often?

## The rows (read)

```sql
SELECT project, machine, min(created_at) / 21600000 AS blk, ... , min(j.created_at) AS created,
       max(j.created_at + j.queued_millis + j.millis) - min(j.created_at + j.queued_millis) AS ran,
       sum(j.millis) AS took, max(j.queued_millis) AS queued
FROM timed t JOIN timed_jobs j ON j.work = t.work AND j.at = t.at JOIN works w ON w.number = t.work JOIN items i ON i.number = w.item
WHERE t.source = 'fast' AND j.created_at IS NOT NULL AND j.queued_millis IS NOT NULL AND j.millis IS NOT NULL
GROUP BY t.reading   -- each run once: not a second reading of a run GitHub gave one number
```

Only runs whose jobs have the time the host created them (kept since 4 December 20:32) are requests the engine can
judge, so the history of every project begins there: Whitefoot 1,224 requests (1,196 on the machine `14900k`, 28 whose
jobs name no machine), wf-agents 710, Firn-wf 103, Halo-wf 66, Whitefoot-kit 37, Snowghost-wf 57. The rows of Whitefoot
are kept in `crates/driver/tests/all/driver/requests_recorded.csv`.

## The replay (computed)

Each request is judged when its run ended (the engine reads it then), by the requests that had come: the line of the run
times of the project's earlier requests (a line is the largest value left once the top one in twenty is set aside, twice,
less the median, from 19 values in 19 separate hours), and the line of the seconds of the machine's earlier hours. A request
that ended is taken to have come at its creation, plus its longest wait, plus its run. `crates/driver/tests/all/driver/requests.rs`
holds the same replay for Whitefoot, whose expected values are those of the separate script.

| Project | Requests | Hours judged | Requests past their line | Hours past their line | Requests past in no said hour |
|---|---|---|---|---|---|
| Whitefoot | 1,224 | 20 | 26 | 1 (22:00 on 7 December) | 16 |
| wf-agents | 710 | 13 | 9 | 0 | 9 |
| Firn-wf, Halo-wf, Snowghost-wf, Whitefoot-kit | 263 | 0 | 0 | 0 | 0 |

The four small projects have fewer than 19 separate hours of requests, so nothing is judged.

- Whitefoot's first long requests were created at 20:59 on 6 December (446 s, 472 s, 500 s) and 21:38 (369 s to 1,111 s),
  against a history of fewer than 19 hours, so none was judged. The first judged request past its line came in at 22:11 on
  6 December: 626 s against a line of 492 s, then 778 s, 780 s and 1,048 s within 8 minutes. Of the 87 requests that ran
  300 s or more on a machine, 26 are past their line, the last created on 7 December at 22:52 (938 s against 656 s).
- The hour rule says one hour: 22:00 on 7 December, in which the jobs took more seconds than the hours before it. Each hour
  of 7 December before it was within its line, because the line is drawn from the hours before, which were already busy
  (at 13:28 the hour's job seconds stood at 4,379 against a line of 12,110, and at 14:57 at 2,735 against 13,578). A hand
  count that the hour passes its line at 22:00 on 6 December was of the number of requests, which the rule does not
  judge an hour by.
- If no observation is handled, the engine says once, at 22:11 on 6 December, because it adds no second observation of a
  machine while the latest is not handled. If each is handled an hour after it was said, it says 7 observations (2 on 6
  December, 5 on 7 December), and 10 if each is handled within 10 minutes (2 and 8). wf-agents has 9 requests past their
  line: 1 observation if none is handled, 2 or 5 if each is handled in an hour or in 10 minutes; its first is at 21:07
  on 6 December (440 s against 81 s).
- The 28 Whitefoot requests whose jobs name no machine (all on 7 December, 94 s to 193 s) are not judged: an observation
  is of a machine.
- The rule was replayed for the requests and the hours only. The cause a queue observation gives needs every job and
  turn on the machine in the hour; the rows kept here hold only fast jobs, so it is tried on constructed machines in
  `crates/driver/tests/all/driver/loads.rs`, not on these records.

## What the paths of a fast reading and of a queue cost (computed)

The question: does the work every arriving fast reading adds (the requests of the project made again from the works'
readings, the usual figures, the judgment of the request and its hour) and the work a queue adds (every reading of the
machine scanned for its worst waits) cost more than a loop that takes a reading every few seconds can bear?

One run of a test of the driver's test program (run 47959377197, a test build on the CI machine, one reading of each
figure, so no spread), over one work holding synthetic readings made from the 1,224 recorded Whitefoot requests repeated:
each a request of one job with a call of three named tests, and one run of the full workflows for every fifth.

| Readings kept | Requests | Requests made again | Usual figures | Judgment of the last request | Worst waits and queue threshold |
|---|---|---|---|---|---|
| 1,469 | 1,224 | 9.3 ms | 2.0 ms | 1.2 ms | 0.4 ms |
| 6,000 | 5,000 | 11.0 ms | 5.4 ms | 4.1 ms | 1.3 ms |
| 12,000 | 5,000 (newest kept) | 27.0 ms | 5.5 ms | 3.5 ms | 2.8 ms |

- An arriving fast reading costs the first three columns once: about 12 ms at 1,224 requests, 20 ms at 5,000, 36 ms with
  12,000 readings behind 5,000 requests. The first `run_tests` call after it reads the figures kept, not made again
  (the test of the count of recomputations).
- The bound of 5,000 requests holds the usual figures and the judgment (5.4 ms and 4.1 ms at 5,000, the same at 12,000),
  and not the making of the requests, which reads every reading of the project's works once: it rose from 11 ms to 27 ms as
  readings doubled. It is the part that grows with what is kept.
- A queue judged scans the readings for the machine's worst waits, 1.3 to 2.8 ms here, and makes each project's requests
  again for its cause (the third column), once in half a minute for a machine and only while a run waits. The scan of
  the full workflows' jobs and the turns, and `Event::Timed` through the store, were not measured here.

At the 836 requests Whitefoot made on its busiest day (one every 100 s) the arrivals add well under a thousandth of the
loop's time. These figures are one run of a test build and say nothing of the spread; not measured: the cost of the
store's write of each reading, the full jobs' scan of a queue.
