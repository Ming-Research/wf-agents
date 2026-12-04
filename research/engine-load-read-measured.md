# What the read of the engine's samples costs

The question, the comparison and what rejects the design were written before the measurement; the numbers are in the last two sections.

## The question

The System page reads what the engine sampled of its own load for the weeks it shows: the sum of each day over the
requests, the processor and the loop, and each route's sum (`store::Samples::read`). The design keeps no sum beside the
rows: a day is summed out of the minute rows by SQL at each read. Does that read, over eight weeks of a store that holds a
year of samples (525,600 rows of `load_samples`, 5,256,000 rows of `request_samples`: about ten routes asked of in every
minute), take no more than 100 ms (median of three reads on CI's machine)?

The daily slots and works are worked out of the works' records for each day of the span (`Occupancy::of` in each day's
window): does that, over 300 days of a crowd of 40,000 stretches, take no more than 100 ms?

## The comparison and what rejects the design

- Over 100 ms for the SQL: a sum of each minute's requests is kept in `load_samples` (the rows `request_samples` hold are
  then read only for the table by route), and the day's sum is read from it.
- Over 100 ms for the days of the works: the daily figures are worked out for the latest days only.
- Under both: the design stands as it is.

## What was measured

One-off tests built the rows by SQL in a new store (one launch, ten routes, a sample of each minute of a year with a row
of requests for every route: 525,600 rows of `load_samples`, 5,256,000 of `request_samples`, 14,400 request rows a
day) and timed the reads on `run_tests`' machine, three runs of each. The weeks are the last eight weeks of the year,
56 days: 80,640 samples and 806,400 request rows. Each test ended in a panic that says its numbers, so that the run
reports them. The tests were removed in the change that records these numbers. Milliseconds, the three runs in order:

| What was read | Runs | Median |
| --- | --- | --- |
| The whole read, rows summed by SQL at each read (the first design) | 424, 488, 423 | 424 |
| Its load per day, over the samples | 20, 19, 19 | 19 |
| Its requests per day, over the request rows | 191, 192, 190 | 191 |
| Its routes, request rows joined to the routes and then grouped | 213, 213, 206 | 213 |
| The same, the request rows grouped and then joined to the routes | 188, 187, 188 | 188 |
| The eight weeks alone: requests per day over the request rows | 192, 191, 190 | 191 |
| The same over a table of the request rows clustered by time (`WITHOUT ROWID`) | 180, 178, 177 | 178 |
| The same read from the sums of the samples, together with the load per day | 26, 25, 25 | 25 |
| The eight weeks alone: routes joined then grouped, rowid table / clustered | 207, 223, 212 / 197, 193, 198 | 212 / 197 |
| The eight weeks alone: routes grouped then joined, rowid table / clustered | 178, 173, 173 / 160, 159, 159 | 173 / 159 |
| The whole read, a sum of each sample's requests kept in `load_samples` | 202, 201, 199 | 201 |

The days of the works: `Occupancy::of` over each of 300 days, from the stretches of 40,000 works' rounds, took 30 ms in
one reading, the most at once 27.

## Result

- The read of eight weeks took 424 ms, over 100 ms, and 191 ms of it was the sum of the request rows by day. So a sum of
  each minute's requests is kept in `load_samples` (`requests`, `failures`, `aborted`, `total_ms`, written with the
  sample's rows in one transaction) and the days are read from it: the days and their requests then take 25 ms.
- A table of the request rows clustered by time takes about 7 % off a read of them and was not taken. Grouping the request
  rows by route before joining their names takes about 12 % off the read by route and was taken.
- The whole read after the change took 201 ms. It is not under 100 ms on this data: the table by route sums the 806,400
  request rows of the span, about 188 ms, and a sum of each minute's requests does not shorten that. The data is every
  route asked of in every minute, 14,400 rows a day; the plan expected a few thousand a day, which is not measured. A
  read of all time, a year of rows here, was not measured; it reads more rows in proportion (a guess, not a measurement).
  Keeping a sum for each route and day, or folding old samples, is what would bring it under 100 ms; it is not part of
  this change.
- The days of the works over 300 days took 30 ms, under 100 ms: the daily figures are worked out for every day of the
  span, as designed.

## What the counting and the timing add to each request and each message

The engine's loop now reads a stopwatch twice around each thing it takes, and each request of the interface passes the
counting layer (a lock, a table keyed by method and route, and the clock read twice). These were measured once, by tests
removed in the change that records them, in the test build (not an optimised one, so the numbers are an upper bound),
on `run_tests`' machine:

- A trivial request through the router, 20,000 of them in each run, three runs: 1,005 and 1,010 ns without the counting
  layer (the first run, 3,263 ns, included a warm-up) and 2,176, 2,190 and 2,243 ns with it. The layer adds about 1.2 µs
  to a request that does nothing; the pages' requests take milliseconds.
- A reading of the stopwatch, 1,000,000 of them in each run, three runs: 25, 24 and 18 ns. The loop reads it twice for
  each thing it takes, so about 40 to 50 ns for each message.

Both are small against what they measure, so nothing is done about them. A request that does something is slower than
the trivial one, and the layer's cost is the same.
