# How much the tests' time rose in a week, who added it, and how often one reading of a test swings, read on 2026-11-30

Whom it serves: the decision `a-new-test-over-the-line-in-three-readings-fails-the-merge-check`, whose reasons it
records, and whoever next judges how the check before a merge reads the time of a new test. It is kept until that
check changes how many times it reads a test or what line it judges by.

The numbers are those of the study of #571, which read the engine's records of wf-agents with `query` on 2026-11-30
(the tables `timed`, `timed_tests`, `timed_jobs`, `test_names` and `pulls`) and worked them out on a local machine. They
are measurements of that day on the records of 111 runs of the full CI and 411,225 readings of tests. #619 did not
work them out again; it uses them as the study gave them.

## What was measured

- Each merge check of the records was matched to a pull request of `pulls` and to main's first-parent history: 70
  checks, from 2026-11-23 20:47 to 2026-11-30 19:14 UTC. The 52 merges (2026-11-23 21:03 to 2026-11-29 09:06) are
  the second to the 53rd of them.
- A test's time in a check is the median of all its readings. A test is new in a merge when no earlier merge check of
  the records has its name.
- For one test, how likely three readings in a row are all over the line was worked out from its readings in all 111
  runs; from that, how likely a merge is to hold at least one such new test; the 52 merges' probabilities added up give
  how many merges a line stops.

## What was found

- Tests' time in a week: 2,896 tests and 509 s in the first check, 4,088 tests and 846 s in the 53rd, 4,552 tests and
  880 s in the 70th. Over the 52 merges the time rose 66%.
- What the 52 merges added: 1,468 new tests and 387 s. #45 added 158 s, #55 52 s, #554 27 s and #87 20 s: together 66%
  of the time added. The next are 14 s, 12 s, 12 s and 10 s, with no break between them. Of the new tests, 177
  (12%) have a median over 200 ms, and they hold 87% of the time added.
- One reading of a test against the test's own median: 2.0 times at the 90th percentile, 3.9 times at the 99th and 7.3
  times at the 99.9th. This is what "4 to 7 times" says in the decision: a single reading can swing that far. The
  study puts it to the eight runners of the machine, which take the processor from each other.
- A line of 200 ms tried backwards on the 52 merges, with a new test failed on its readings over the line:
  - One reading: 38.7 merges stopped, of which 5.6 only because a reading swung over the line.
  - Three readings, all over: 32.9 merges stopped, of which 1.2 only because of a swing. The four works above are
    stopped with certainty: each has a new test all of whose readings are over the line.
  - Of the 177 new tests with a median over the line, about 48 read under it once in three and get in: nearly all take
    200 to 500 ms and add 15 s together; none of the 49 over 1 s gets in.
- That the second and third readings are independent of the first: in 69 pairs of full runs less than 15 minutes
  apart, a test with a median of 1 s or less that read over 1 s the first time read over it again the next time in 31%
  of the pairs, against 28% if the two were independent. It was checked at 1 s, not at 200 ms.

## What it does not show

- The study read the full runs. The reading of a run again is made by the fast workflow, with only the named tests; the
  readings of the two differ little (`research/test-times-measured.md`, taken on 2026-11-22).
- The count of merges stopped uses each test's readings in all 111 runs, those after its merge too, so a test changed
  later skews it.
- Whether a work added a test was matched by the function names and titles in its commits; 30 tests were not matched.
