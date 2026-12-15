# Cost of delivering owner waits to the architect

Does finding owner waits in the driver slow ordinary project notices, and does watching the new datum slow an ordinary
K1 gather? Compare the merged base, its twin and the candidate with `test-instructions` on the same machine. Count
`driver::happened::a_work_that_reaches_a_limit_tells_the_architect_once` for ordinary notice processing on a flow
without the new watch and
`engine_loop::architect::twenty_new_versions_of_what_happened_and_what_architects_say_run_k1_at_once` for gathering
on the repository's architect flow. Investigate an increase above 5% and 20 million instructions if the comparison
interval also lies above the twin's. These cases cover the unchanged path for notices and the architect's ordinary
walk. The new branch that finds and delivers waits is covered by the fast workflow's per-test times.

The regression in `driver::happened::a_question_that_stops_a_work_runs_the_architect_without_gathering` compares
when K1 becomes runnable. In the old flow, an idle K1 remains waiting when this event is below the gather threshold.
The new flow makes it runnable in the same driver call, with the clock unchanged.

On 2026-12-12, [six rounds of test-instructions](https://github.com/Ming-Research/wf-agents/actions/runs/48987196735)
compared `9d4ac54be` with `835441009` on one core. The ordinary limit notice took 154.29 million instructions
on the base and 154.75 million on the candidate (+0.29% to +0.30%). The ordinary K1 gather took 59.63 million on
the base and 60.38 million on the candidate (+1.24% to +1.25%). The twin agreed with the base in both cases.
Both increases are within the stated allowance. These tests measure the instruction count of their whole cases.

The review changes were measured in [six more rounds](https://github.com/Ming-Research/wf-agents/actions/runs/49014777917)
on one core, comparing `bcf89ead2` with `7da8b53a2`. The ordinary limit notice took 154.35 million instructions on
the base and 154.82 million on the candidate (+0.30% to +0.31%). The ordinary K1 gather took 59.68 million on the
base and 60.40 million on the candidate (+1.19% to +1.20%). The twin agreed with the base in both cases. Both
increases were within the stated allowance.

The call progress change was not measured: it is not an optimization or a slowdown, and the fast workflow times the
tests of its path.
