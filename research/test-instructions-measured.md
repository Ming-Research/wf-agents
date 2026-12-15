# What the measurement `test-instructions` showed on the NUC

This record explains how #990 chose the resolution of `test-instructions` and what #948 and #988 measured on the NUC.

## Where the figure of 1 in a hundred comes from

The initial resolution of 1 in a hundred of the base's count came from a reading on another machine with another tool.
The reading is the project architect's of 2026-12-08, kept with the work of
#948 at commit 6aba441a9 of its branch (`research/tests-slower-since-pr699.md`, `research/tests-slower-since-pr699/grown.tsv`):

- It counted the instructions of each of the 5,186 tests that main before PR 699 (8c1fbef11) and the merged head
  (394b39c29) both have, with a probe in the tests' allocator (never merged) that opened one counter for each kind of core
  of the 14900K as the process's first allocation, then printed the sum as the process exited.
- Of them 3,231 grew. Their count on main was 358.2 G, a second reading of main of the same tests differed from the
  first by 0.95 G in all, which is 0.27% (0.95 over 358.2).
- Of those 3,231, one test differed between the two readings of main by more than 5% and more than 20 M instructions:
  `host::github::app::tests::no_call_is_made_without_the_installations_token_and_why_is_said`, 345 M and 457 M. It makes
  a 2048-bit RSA key with `openssl genrsa` in each run, and the search for primes is random.

So the count of most tests changes far less than 1 in a hundred between two runs of one commit, and a test that runs a
random search does not. A test of that kind has a twin ratio wider than the resolution, and its piece ends at the
limit with no conclusion, which the measurement says; it is not made to pass.

## Why it runs on the NUC and not on the 14900K

On 2026-12-11 the probe of #948 counted nothing on the 14900K in three fast runs of GitHub Actions (48906465708, 48906469642
and 48906953963): every test printed `probe instructions 0 refused=true`. The last run printed `errno [2, 0] kinds [0, -1]
paranoid Ok("-1\n")`: `/sys/bus/event_source/devices/cpu_core` and `cpu_atom` did not exist, the generic event of
instructions was refused with ENOENT, and `perf_event_paranoid` allowed everything. The same probe had counted on that machine
type on 2026-12-08. The owner's account of #990 is that the 14900K is a Hyper-V virtual machine, and that the measurement
was moved to the bare-metal NUC once because the virtual machine could not open the processor's counters. The source of
the runs is commit 6aba441a9 of the branch of #948, `research/tests-slower-since-pr699.md`, section 'The counters are not
there'. The NUC is an i7-6770HQ (`research/nuc-fast-check-measured.md`), a processor with one kind of core. #988's
`call/43` and `call/45` used the final commit pair. Both opened the generic counter as the runner's user and returned
positive counts.

## The question

Does the counter measure the named test's user-space instructions, including its child processes, and does the
candidate-to-base ratio track a change within the declared resolution?

## Validation criteria

The original NUC validation plan called for a `test-instructions` run with at least two named tests that make no
random choices.

1. Noise. Each named test needs at least 12 rounds in one run and a twin-to-base 95% interval within 1% of 1. If any
   test's interval extends outside that limit, use the observed intervals to choose a new resolution.
2. Known amount. Multiply the instruction count of a compiled loop body by its iteration count. The measured increase
   from adding the loop must be within 10% of that figure. #988 omitted this check. #948 ran it.
3. Startup. Count an exit-only program and the start of Python. The exit-only count must be below both 1 million
   instructions and one tenth of the Python startup count. #988 omitted this check. #948 ran it.

For #988's savings, the no-play control's candidate-to-base interval had to lie within 1% of 1. An interval outside
that limit would invalidate the savings claim.

Also rejected, as a fault and not a result: a counter that cannot be opened on the NUC (the run fails and says the error;
the work stops and asks the owner), a name that no command is recorded for, and a slice whose prepare phase did not
record exactly one command for each piece.

## The NUC's numbers

### Counter validation in #948

On 2026-12-12 `run_tests` ran the validation probe f30f7a27e1c05800f7d16382801bf2b8efb5a285 against its parent,
d320e290c113bdca2b0eac6d24f609d3fc5cc97d, and a twin of the parent. The harness arranged six rounds in one job.
The probe started two fresh counted processes per side and test in each round, for 12 paired readings per test.
It kept both counts in the artifact (`instructions` and `repeat`). The table uses both readings. The interval runs
from the third to the tenth ordered paired ratio, with 96.14% coverage under independent sampling. The test
seconds are medians for the base's single process. The `took` column is the median for the base's whole round,
including both test processes and the two startup controls. [Validation run](https://github.com/Ming-Research/wf-agents/actions/runs/48992209981)

| Test (`store::round_trip::`) | Base, M | Twin, M | Twin ratio, % off 1 | Test seconds | `took` seconds |
|---|---:|---:|---:|---:|---:|
| `a_new_work_loads_with_nothing_kept_of_it` | 44.805844 | 44.805001 | −0.002455 to +0.000833 | 0.01857 | 0.12416 |
| `a_run_that_finished_waiting_for_a_block_loads_back_waiting_for_it` | 56.891959 | 56.892714 | −0.000318 to +0.002304 | 0.02476 | 0.13725 |
| `a_write_said_to_a_cell_loads_back_said_to_it` | 44.692152 | 44.692085 | −0.002000 to +0.001781 | 0.01871 | 0.12763 |

The first two test bodies were unchanged. Each twin interval includes 1 and stays within 0.0025% of it.

For the known amount, the candidate added a loop only to `a_write_said_to_a_cell_loads_back_said_to_it`.
`objdump` checked a backward branch after `dec`, `nop` and `nop`, with a register initialized to 25 million.
The four instructions per iteration predict 100 M. The median paired increase was 99.999919 M (interval 99.998775
to 100.001315 M). The candidate's single-process median was 0.02612 s. An earlier probe tried to locate the loop by
symbol name, which failed because the CI profile strips symbols. The successful probe found it by its instructions
in `.text`. [First run](https://github.com/Ming-Research/wf-agents/actions/runs/48983179792)

The exit-only ELF program retired four instructions in every reading. The Python process that exits after `pass`
retired a median of 37.162120 M (range 37.088867 to 37.237729 M). Four is below both one million instructions and
one tenth of each Python reading. Both controls met their thresholds. The noise readings met the 1% threshold
across 12 pairs, collected as two pairs per workflow round.

The noise over 12 workflow rounds came with the measurement of Part 1 on 2026-12-14 (candidate ef8a79a55, base main at
07b413eec7, a twin of the base; one request of 60 pieces). Four deterministic pieces ran to round 12 in two slices, because
the twin's interval held no 1 at the sixth round: runs 49031726343 (rounds 1 to 6) and 49034977962 (rounds 7 to 12).
Their twin-to-base 95% intervals, as parts in a hundred off 1, with the engine's reading of each:
[Run 49031726343](https://github.com/Ming-Research/wf-agents/actions/runs/49031726343)
[Run 49034977962](https://github.com/Ming-Research/wf-agents/actions/runs/49034977962)

| Piece | Rounds | Twin over base | The engine says of the twin |
|---|---:|---:|---|
| `host::github::tests::continued::a_branch_only_github_holds_is_fetched_and_started_from_its_head` | 12 | -0.02 to +0.01 | holds 1 |
| `host::github::tests::fast::what_a_failed_test_said_is_kept_whole` | 12 | -0.02 to -0.00 | holds no 1 |
| `host::github::tests::red::a_check_that_fails_on_the_full_workflows_and_passes_again_on_the_commit_passes_it_and_is_observed` | 12 | -0.02 to -0.00 | holds no 1 |
| `system::tests::a_projects_file_the_worktree_lacks_is_said` | 12 | -0.00 to -0.00 | holds no 1 |

All four are inside 0.02% of 1, far inside the 1% limit, so the noise criterion is met on four tests where it asks for
two. For three of them the engine counts the candidate's comparison as no conclusion, because the twin's interval
excludes 1 by under 0.02%, which is a hundred times narrower than the resolution it judges to; their candidates differ
from the base by -29.0%, -27.4% and -0.18%. The 56 other pieces of the request ended at the sixth round with the twin's
interval holding 1, within 0.03% of it. The 29 pieces of the second request of that day (run 49033255750, six rounds)
all held 1 within 0.4%; the widest, -0.39 to +0.40%, is `engine::items::a_work_is_paused_written_and_cancelled_and_a_cell_not_at_its_limit_is_not_let_go_from_the_command_line`, which
starts the engine as a program. A narrower request (resolution 0.00001, three `store::round_trip` tests) was
cancelled by someone else (run 49034366540) and was not run again, since this request answers the question.

### Driver fixture comparison in #988

In `call/45` on 2026-12-12, #988 measured base and twin `1371ba8dd3b272a92b1bcccfe22912a445140dbc` against candidate
`84bf58497f293b60bb6f57575805dd04181e73a0`. All 22 tests finished after six rounds in one slice on one NUC core.
The job passed in 996 s. The engine held the NUC for 1015 s after waiting 5739 s for its turn.
[GitHub Actions job](https://github.com/Ming-Research/wf-agents/actions/runs/49011044018/job/150750131310)

The no-play control's candidate-to-base 95% interval was −0.03% to +0.04% around 1. All 22 twin intervals contained 1
and lay within the 1% limit. Across the 22 intervals the lowest endpoint was −0.02% and the highest was +0.04%.
The six-round results support using the declared 1% resolution for these 22 tests. `call/43` reached 12 rounds for
`share_00` alone and the engine flagged another job during
its first slice. [Sample results](flow-compile-once-measured.md#sample-on-the-nuc)

The table follows the order of the [named tests](flow-compile-once-measured.md#what-is-measured). The three counts are
medians in millions of user-space instructions. The difference is the base median minus the candidate median, shown
also as a percentage of the base median. Ratio changes are percentages off 1. Brackets give the 95% interval for the
median of the paired round ratios. The last column gives median timed-phase seconds in base, twin and candidate order.
The 396 CSV rows cover six rounds for every test and side and sum to 495.2 timed-phase seconds. The control's observed
difference is within resolution.

| Test | Base (M) | Twin (M) | Candidate (M) | Base − candidate (M, %) | Candidate/base change (%, 95% interval) | Twin/base 95% interval (%) | Median `took` (s) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| `share_00` | 3954.749110 | 3954.723060 | 3896.459714 | 58.289396 (1.47%) | -1.47 [-1.48 to -1.47] | 0.00 to 0.00 | 2.089 / 2.080 / 2.066 |
| `share_01` | 3929.428573 | 3929.444810 | 3870.615034 | 58.813539 (1.50%) | -1.50 [-1.50 to -1.49] | 0.00 to 0.00 | 2.065 / 2.068 / 2.035 |
| `share_02` | 3999.032914 | 3999.046134 | 3939.999291 | 59.033623 (1.48%) | -1.48 [-1.48 to -1.47] | 0.00 to 0.00 | 2.106 / 2.108 / 2.077 |
| `share_03` | 3943.184904 | 3943.238614 | 3884.220668 | 58.964236 (1.50%) | -1.50 [-1.50 to -1.49] | 0.00 to +0.01 | 2.071 / 2.071 / 2.044 |
| `share_04` | 4015.526811 | 4015.530094 | 3956.837307 | 58.689504 (1.46%) | -1.46 [-1.47 to -1.45] | -0.01 to 0.00 | 2.123 / 2.119 / 2.092 |
| `share_05` | 4010.357096 | 4010.267466 | 3952.311039 | 58.046057 (1.45%) | -1.45 [-1.45 to -1.44] | 0.00 to 0.00 | 2.110 / 2.109 / 2.084 |
| `share_06` | 4342.679416 | 4342.650088 | 4251.414871 | 91.264545 (2.10%) | -2.10 [-2.10 to -2.10] | 0.00 to 0.00 | 2.273 / 2.272 / 2.230 |
| `share_07` | 4359.342457 | 4359.377491 | 4267.366761 | 91.975696 (2.11%) | -2.11 [-2.11 to -2.11] | 0.00 to 0.00 | 2.283 / 2.279 / 2.238 |
| `share_08` | 4808.210933 | 4808.283508 | 4715.966244 | 92.244689 (1.92%) | -1.92 [-1.92 to -1.92] | 0.00 to +0.01 | 2.487 / 2.478 / 2.445 |
| `share_09` | 4838.839653 | 4838.807117 | 4746.831212 | 92.008441 (1.90%) | -1.90 [-1.90 to -1.90] | 0.00 to +0.01 | 2.506 / 2.501 / 2.462 |
| History with no stop | 3164.797269 | 3164.870288 | 3106.633738 | 58.163531 (1.84%) | -1.84 [-1.84 to -1.84] | -0.01 to +0.01 | 1.775 / 1.780 / 1.748 |
| Store fails at the second `steps` call | 3290.996122 | 3291.011100 | 3232.540983 | 58.455139 (1.78%) | -1.78 [-1.78 to -1.77] | 0.00 to +0.02 | 1.736 / 1.733 / 1.709 |
| No-play control | 4.071109 | 4.071133 | 4.070697 | 0.000412 (0.01%) | -0.01 [-0.03 to +0.04] | -0.02 to +0.04 | 0.075 / 0.075 / 0.075 |
| `driver::adding` | 1007.262386 | 1007.260334 | 932.476975 | 74.785411 (7.42%) | -7.42 [-7.42 to -7.42] | 0.00 to 0.00 | 0.447 / 0.447 / 0.422 |
| `driver::dependencies` | 197.089084 | 197.085564 | 188.807662 | 8.281422 (4.20%) | -4.20 [-4.21 to -4.19] | -0.01 to 0.00 | 0.176 / 0.176 / 0.174 |
| `driver::entries` | 211.695122 | 211.700540 | 203.290720 | 8.404402 (3.97%) | -3.97 [-3.98 to -3.97] | -0.01 to +0.01 | 0.186 / 0.185 / 0.182 |
| `driver::happened` | 174.988370 | 174.989167 | 166.627401 | 8.360969 (4.78%) | -4.78 [-4.79 to -4.77] | -0.01 to 0.00 | 0.165 / 0.165 / 0.162 |
| `driver::pinning` | 139.484343 | 139.484550 | 131.158068 | 8.326275 (5.97%) | -5.97 [-5.97 to -5.97] | 0.00 to 0.00 | 0.133 / 0.134 / 0.131 |
| Keeps its turn while main moves | 279.338805 | 279.351353 | 271.014239 | 8.324566 (2.98%) | -2.98 [-3.00 to -2.95] | -0.01 to +0.01 | 0.239 / 0.238 / 0.235 |
| Passes its turn while paused | 271.680846 | 271.675976 | 263.338517 | 8.342329 (3.07%) | -3.07 [-3.08 to -3.06] | -0.01 to +0.01 | 0.229 / 0.229 / 0.225 |
| Misreads the flow version a work is on | 393.857188 | 393.857175 | 318.804576 | 75.052612 (19.06%) | -19.06 [-19.06 to -19.05] | 0.00 to 0.00 | 0.204 / 0.202 / 0.178 |
| Misreads the flow version a work ended on | 293.621063 | 293.620084 | 251.875943 | 41.745120 (14.22%) | -14.22 [-14.22 to -14.21] | 0.00 to 0.00 | 0.199 / 0.198 / 0.186 |
