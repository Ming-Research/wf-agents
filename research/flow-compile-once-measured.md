# What compiling the deliver flow once per process saved in 22 driver tests

For: whoever reads how much #974 saved (the repository's deliver flow is compiled once for each test process and the home
flow is derived from it), and the reviewers of the work that measures it (#988).
Written: 2026-12-11, before the final commit pair was measured.

An earlier `share_00` sample used base `1c2b41e88` and candidate `18562c1a1` in #988's `call/14`.
The first request for the final candidate, `call/25`, stopped before dispatch when GitHub returned HTTP 403 while
listing runners. After runner access was approved, `call/43` measured the sample and `call/45` measured all 22 tests
on the final pair. The results below come from those two calls.

## The question

How many user-space instructions does #974 save in the tests it changes? Each named test is counted on the NUC by the
declared measurement `test-instructions`, on the commit before #974 and on a commit with #974's change, and the
difference is the saving.

## The two commits

- Before (the base): `1371ba8dd`, the commit on main that #974 was merged onto. Its tree has no #974 change. Not used: the
  commit the item names, `403437fb1`, because #974 does not apply there (`git merge-tree --write-tree --merge-base
  e5211006d^ 403437fb1 e5211006d` exits 1, with a conflict in `crates/web/tests/all/routes/system.rs`).
- After (the candidate): commit `84bf58497f293b60bb6f57575805dd04181e73a0`, on parent `1371ba8dd`. Its tree is the tree
  of `e5211006d` (#974's merge) with two files of main added: `measure/test-instructions` and
  `ci/measure_test_instructions.py` (main's blobs `0ee18557` and `8015426f`). `git diff --name-only e5211006d` on it
  lists only those two files. The engine publishes the candidate to a branch for each measurement request. The candidate
  stays out of the work branch and main.
- Why the candidate carries the two files: the measurement runs the file `measure/<name>` of the candidate, and that file
  runs `ci/measure_test_instructions.py` from the candidate's checkout (`.github/workflows/measure.yml:8`;
  `measure/test-instructions:9`). The commit #974 landed on has neither file.
- Why the base needs none of them: each side is a detached worktree of its own commit (`.github/workflows/measure.yml:130`),
  and the candidate's file runs in each side's root.
- Other pair considered and not used: main's head with #974's change taken back out. Its before state is today's code
  without #974, not the commit #974 landed on. It needs a three-way merge, which was checked not to leave a file
  unexplained, but it is not exact. The pair above measures the commit #974 landed on, with nothing else changed.
- Direction: the base is the before state and the candidate the after state. #974 saves where the candidate's count is
  below the base's. The saving is base minus candidate, and the ratio candidate to base is below 1.
- The twin is a second worktree of the base commit. Its comparison with the base is the run's own noise.

## What is measured

The test names are the ones nextest gives (the `driver::stops` group of `.config/nightly.toml` filters them by
`test(/^driver::stops::/)`). Each is defined at the candidate in the file named.

- The ten shares of the stop test (`crates/driver/tests/all/driver/stops.rs`): `driver::stops::a_history_stopped_at_any_call_of_the_store_ends_as_it_does_with_no_stop::share_00`
  to `share_09`. Each plays the history for its share of the cases.
- Two tests that play the history at least twice (read from their source):
  `driver::stops::the_history_with_no_stop_ends_the_same_checked_after_every_call_or_not` and
  `driver::stops::a_store_failing_at_the_second_call_of_steps_is_both_kept_and_not_kept_by_the_driver`.
- One control that plays nothing: `driver::stops::every_share_of_the_cases_of_a_stopped_history_has_a_test`. It reads its
  own source text, so its change must be none.
- Nine driver tests selected by a source scan for multiple driver setup calls:
  `driver::adding::an_add_cut_short_at_any_call_of_the_store_leaves_all_of_it_or_none_and_the_work_never_runs_unpaused`,
  `driver::dependencies::an_item_added_after_its_dependency_merged_says_so_from_its_first_entry_and_starts_when_let_on`,
  `driver::entries::the_owners_message_in_a_talk_adds_one_entry_to_its_projects_root_and_the_architects_none`,
  `driver::happened::a_batch_tells_another_projects_architect_of_an_item_it_depends_on_cancelled`,
  `driver::pinning::an_item_holds_before_its_merge_and_no_more_by_changes_that_keep_their_why`,
  `driver::turn::a_work_whose_check_passed_keeps_the_turn_through_the_act_that_main_moving_calls_for_before_its_merge`,
  `driver::turn::the_work_that_has_the_turn_and_waits_for_a_slot_draws_the_slot_and_passes_the_turn_on_while_it_is_paused`,
  `driver::versions::the_engine_does_not_start_on_a_table_that_misreads_a_version_a_work_is_on`,
  `driver::versions::the_engine_does_not_start_on_a_table_that_misreads_the_version_a_work_ended_on`.

Twenty-two tests in all. Not measured: the engine, service, web and carry tests. Shared helper functions make their calls,
so a static count cannot give how many times each of their test processes compiles the flow. This record claims no saving
for them and no total for the whole suite.

## Where the fixtures compile default flows

Before #974, `with_homes` compiles each default flow it needs to add. A list missing both defaults causes two compiles.
`H::with_project_slots` and `H::install` fill the list before opening the driver. `H::reopen` passes the existing,
already filled list. The additional `with_homes` call inside `open_with_policy` then has both defaults and does no
compilation. These paths are in `1371ba8dd:crates/driver/tests/all/support/mod.rs`.

In the stop tests, `play` starts with numbered flows and later calls `move_the_works`, which installs renumbered
flows. Both lists omit the defaults, so a play reaches two fill-ins that each compile both defaults on the base.
In the adding test, the `H::new()` inside the nested loops fills the defaults on each iteration. The `reopen` later
in each iteration reuses that filled list. The relevant paths are in `driver/stops.rs` and `driver/adding.rs` under
`crates/driver/tests/all/`.

After #974, the first request for either default compiles the deliver flow once per process. Later requests reuse it,
and a missing home flow is derived from a copy of it (`crates/repo_flows/src/lib.rs`). The work removed by #974 depends
on how often the test supplies a list missing defaults. The measurement gives whole-test instruction differences.
It leaves the cost of deriving the home flow unmeasured on its own.

## Assumptions used before the run

The cost of one compile of the deliver flow was measured earlier at 1.1 to 1.6 ms of wall time, on the project's fast
runners (`research/driver-stops-time-measured.md`). Before the NUC run, we used that cost and assumed one default
fill-in per play. The resulting wall-time estimates were 2% to 9% for the shares, 0.5% to 0.8% for the history with
no stop, and 1.7% to 2.4% for the store-failing test. These historical estimates omit the fill-in at the flow version
change. The source scan of the other nine tests also gave call sites only, so it cannot establish their runtime
compile counts. The instruction-count comparison used the criteria below.

## Comparisons, and the results that reject them

1. Control: the control's ratio of candidate to base must have a 95 percent interval within 1 plus or minus 0.01. If not,
   the measurement is biased, and no saving is claimed.
2. Twin: for each of the 22 tests, the twin's interval (the base measured against its own twin) must lie within 1 plus or
   minus 0.01. A test outside it is listed here, and the record proposes a resolution for the measurement's declaration in
   `wf-agents.toml`. That file is protected, so this work does not change it.
3. Shares: a drop of 1 to 15 percent of the base, with an interval that excludes 1, confirms the prediction for that share.
   An interval that contains 1, or a drop outside that range, rejects it for that test, and the cause is sought before any
   figure is claimed. For the two play tests and the other nine tests the record says detected or not detected,
   with no claim below 1 percent.

The comparisons use the same test entry points on both sides. The no-play control checks for a difference where the
fixture code is unused. A separate exit-only run would have measured startup cost and was omitted.

## Known-loop check: not run

The check would add a loop of known instruction count to one test. The drafted form, inline assembly, cannot be built: the
workspace forbids unsafe code (`Cargo.toml:14`, `unsafe_code = "forbid"`, inherited by the driver's tests through
`crates/driver/Cargo.toml`'s `[lints] workspace = true`), and inline assembly needs an unsafe block. The other forms that
work need either a disassembly step in the measurement tool or an exception to the rule. The owner chose not to run this
check. So the counter's reading of added code is not checked, and the saving rests on the control and the twin.

## Sample on the NUC

Both jobs of `call/43` passed in 526 s each. [The first job ran rounds 1–6](https://github.com/Ming-Research/wf-agents/actions/runs/48981545795/job/150655348714)
and [the second ran rounds 7–12](https://github.com/Ming-Research/wf-agents/actions/runs/48996155197/job/150701738729).
The engine found the first slice already on the NUC and reported another job busy there during that slice. It marked
that slice's readings as possibly disturbed and could not report how long it held the machine. The second slice held
the NUC for 542 s after waiting 2990 s for its turn.

The medians were 3954.650522 M instructions for base, 3954.598244 M for twin and 3895.758090 M for candidate. The
candidate median was 58.892432 M instructions lower, or 1.49% of base. The candidate-to-base 95% interval
was 1.48% to 1.49% lower. The twin interval contained 1 and both endpoints rounded to a change of 0.00%.

The CSV gives `took` in seconds for the timed phase. The result gives no separate prepare times for base, twin and
candidate.

| Round | Base (s) | Twin (s) | Candidate (s) |
| ---: | ---: | ---: | ---: |
| 1 | 2.059268 | 2.088540 | 2.062453 |
| 2 | 2.080507 | 2.082537 | 2.067734 |
| 3 | 2.062647 | 2.075799 | 2.080595 |
| 4 | 2.163452 | 2.091374 | 2.050224 |
| 5 | 2.142327 | 2.116621 | 2.068172 |
| 6 | 2.082460 | 2.078689 | 2.054015 |
| 7 | 2.182304 | 2.092115 | 2.053625 |
| 8 | 2.079643 | 2.084976 | 2.077383 |
| 9 | 2.061830 | 2.097572 | 2.058513 |
| 10 | 2.158760 | 2.079281 | 2.063148 |
| 11 | 2.111170 | 2.090790 | 2.051487 |
| 12 | 2.086974 | 2.086324 | 2.027634 |

The timed rows sum to about 37.5 s per slice. If all 22 tests took as long as `share_00` and the rest of each job took
the same time as in the sample, a six-round slice would take about 22 minutes. This estimate is for sizing the run.
The engine stops taking slices when the pieces are decided or the declared time budget stops it.

## Full run on the NUC

In `call/45` on 2026-12-12, 21 of the 22 tests executed fewer instructions after #974. Summing the medians for one
invocation of each of those 21 tests gives 1,077.57 million fewer instructions, or 2.09% of their base sum. All 22 tests
finished in six rounds. The full job took 996 s, about 17 minutes, compared with the 22-minute estimate from the sample.
[Counts, intervals and timings for all 22 tests](test-instructions-measured.md#the-nucs-numbers)

- Each of the ten shares saved 58.05 to 92.24 million instructions, or 1.45% to 2.11% of its base. All ten met the
  recorded prediction of a drop between 1% and 15% with an interval that excludes no change.
- The history with no stop saved 58.16 million instructions (1.84%). The test where the store fails at the second
  `steps` call saved 58.46 million instructions (1.78%). Both intervals exclude no change.
- The nine tests selected by the source scan each had a detectable drop, from 8.28 to 75.05 million instructions
  (2.98% to 19.06%).
- The no-play control met the criterion. Its interval was −0.03% to +0.04%. Every test's twin interval lay within
  1% of no change, supporting the declared resolution for this set.
