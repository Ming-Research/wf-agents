# What the measurement `test-instructions` showed on the NUC

For readers checking the resolution of `test-instructions` and the reviewers of #990, which added it.
Written: 2026-12-11, before any measurement of the measurement.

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

Does the ratio of the candidate's count to the base's track the change in the named tests within the resolution, with the
no-change control? #988 checked the noise and control. Added-code scaling and separate startup costs remain unchecked.

## Validation criteria

The original NUC validation plan called for a `test-instructions` run with at least two named tests that make no
random choices.

1. Noise. Each named test needs at least 12 rounds in one run and a twin-to-base 95% interval within 1% of 1. If any
   test's interval extends outside that limit, use the observed intervals to choose a new resolution.
2. Known amount. Multiply the instruction count of a compiled loop body by its iteration count. The measured increase
   from adding the loop must be within 10% of that figure. The owner chose to omit this check in #988. The counter's
   reading of added code remains unchecked.
3. Startup. Count an exit-only program and the start of Python. The exit-only count must be below both 1 million
   instructions and one tenth of the Python startup count. The owner chose to omit this check in #988. Absolute
   startup cost remains unchecked.

For #988's savings, the no-play control's candidate-to-base interval had to lie within 1% of 1. An interval outside
that limit would invalidate the savings claim.

Also rejected, as a fault and not a result: a counter that cannot be opened on the NUC (the run fails and says the error;
the work stops and asks the owner), a name that no command is recorded for, and a slice whose prepare phase did not
record exactly one command for each piece.

## The NUC's numbers

In `call/45` on 2026-12-12, #988 measured base and twin `1371ba8dd3b272a92b1bcccfe22912a445140dbc` against candidate
`84bf58497f293b60bb6f57575805dd04181e73a0`. All 22 tests finished after six rounds in one slice on one NUC core.
The job passed in 996 s. The engine held the NUC for 1015 s after waiting 5739 s for its turn.
[GitHub Actions job](https://github.com/Ming-Research/wf-agents/actions/runs/49011044018/job/150750131310)

The no-play control's candidate-to-base 95% interval was −0.03% to +0.04% around 1. All 22 twin intervals contained 1
and lay within the 1% limit. Across the 22 intervals the lowest endpoint was −0.02% and the highest was +0.04%.
The six-round results support using the declared 1% resolution for these 22 tests. The original 12-round noise
criterion remains open. `call/43` reached 12 rounds for `share_00` alone and the engine flagged another job during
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
