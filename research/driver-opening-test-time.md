# Time spent in the driver's ordinary reopening test

This record is for the engineer changing the ordinary reopening test and the reviewer checking the result.
It lives here with the driver test measurements and can be removed when a later measurement replaces it.

## Question and comparison

Does the test spend most of its time opening the driver on a populated store, or setting up and checking the case?
Time one execution of the existing test in the fast workflow. Keep all assertions, including the check at drop.
Read elapsed time for setup, the work history, the two snapshots, reopening and the final assertions. Within those
phases, time flow loading, opening SQLite, `Driver::open`, the harness's general check and its reads of the stored
works. The nested times are part of their enclosing phase.

Treat a phase as the main contributor only if it accounts for at least half the test body. If none does, report
the split. Treat a timing as a lead until a same-test comparison isolates a removable operation and shows the
effect. For any candidate, keep the same six work histories, the exact pending effects and the restart record checks.

## Earlier runs

The records in `timed` and `timed_tests` give 61 passing full runs from 49601911651 to 49746171095, ranging from
233 to 463 ms. The full runs [49772282099](https://github.com/Ming-Research/wf-agents/actions/runs/49772282099)
and [49775524553](https://github.com/Ming-Research/wf-agents/actions/runs/49775524553) give 292 and 266 ms.
The two #1381 fast runs [49742783543](https://github.com/Ming-Research/wf-agents/actions/runs/49742783543)
and [49743681879](https://github.com/Ming-Research/wf-agents/actions/runs/49743681879) give 319 and 246 ms.
Two #1376 fast runs on the same commit, [49771284995](https://github.com/Ming-Research/wf-agents/actions/runs/49771284995)
and [49771693441](https://github.com/Ming-Research/wf-agents/actions/runs/49771693441), give 254 and 381 ms.
The engine picked GitHub-hosted runners for these runs. The test result rows do not identify the machine, so
these records do not establish the cause of the spread.

## First reading

[Fast check 49777359060](https://github.com/Ming-Research/wf-agents/actions/runs/49777359060) ran commit
`9d510893bc`. The test exited with 101 at the timing print after its assertions and harness drop. Nextest reported
229 ms. The body took 221.9 ms. Building the work history took 123.2 ms, fixture setup 18.6 ms, reopening 48.0 ms,
the two full store dumps 8.7 ms together, finishing cancellation 14.2 ms, and dropping the harness 7.4 ms. The
21 calls of the general check used 76.0 ms across the phases. The two calls of `Driver::open` used 27.5 ms across
setup and reopening. The opening helper's two separate reads of all stored works took 10.1 ms.

## Comparison of one parent with a parent per case

The six cases have no dependencies on one another. The default fixture adds one paused deliver item as parent
of each case, under the same paused root. Compare that history with the six cases added under one paused deliver
item with the same root. Keep the original actions, checks and store. Time each with a fresh store in the same
test process, in the order separate, shared, shared, separate, to vary which runs first. Compare body time in
both pairs and report the breakdown. Keep this direction only if both pairs show a shorter body by at least 10%
and all assertions pass. Repeat the final comparison in separate processes when verifying the change.

## Paired readings

[Fast check 49778178136](https://github.com/Ming-Research/wf-agents/actions/runs/49778178136) ran commit
`fc168a2cd`. All four executions passed the assertions and ran the final harness check. The test exited with
101 at the timing print. Times are in milliseconds. The check time overlaps the other columns.

| Order | Parents for six cases | Stored works | Test body | Build history | Reopen | Time in 21 harness checks |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 1 | Separate | 13 | 191.0 | 113.6 | 35.5 | 65.2 |
| 2 | Shared | 8 | 145.2 | 85.5 | 27.5 | 49.1 |
| 3 | Shared | 8 | 147.2 | 86.8 | 27.5 | 49.4 |
| 4 | Separate | 13 | 185.3 | 111.8 | 36.0 | 63.9 |

Sharing the parent reduced body time by 24.0% and 20.6% in the two pairs, exceeding the 10% criterion in both.
The test still opened a populated SQLite file. It checked the same six work states, exactly the four expected effects
before reopening, equality of the complete ordered lists before and after reopening, and the same pause, launch and
cancellation assertions. Each case kept its original flow and action sequence. The separate parents were all fixture
work kept paused.

## Comparison of the clean test

Use `test-instructions` to compare the ordinary test on the clean change and its unchanged main base, with a twin
of that base to check the spread. On the NUC, run only the test's recorded nextest command, in a fresh test process
each time. The change clears the comparison if the candidate-to-base interval lies below 1 after accounting for
the twin.

[Measurement 49779519259](https://github.com/Ming-Research/wf-agents/actions/runs/49779519259) ran six rounds on one
NUC core, comparing `79228fe5b7` with base `542a040e6f` and its twin. Median user-space instructions fell from
598.43 million to 464.17 million. The 95% interval for the change was a reduction of 22.43% to 22.44%. The twin
count was 598.40 million and its interval held the base. The measurement command's median wall time, including
its own startup, was 369.2 ms for the base, 369.8 ms for the twin and 298.5 ms for the change.

[Fast check 49779319644](https://github.com/Ming-Research/wf-agents/actions/runs/49779319644) passed the ordinary
test on `79228fe5b7`. Its JUnit time was 158 ms.
