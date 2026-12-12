# What the measurement `test-instructions` must show on the NUC

For: the first work that runs the measurement `test-instructions` on the NUC (#948, #975 or #988), and the reviewers of
the work that added it (#990).
Kept: until the three comparisons below are filled in with the NUC's numbers and the resolution of the declaration
(`wf-agents.toml`, `[ci.measure.test-instructions]`) is confirmed or changed by them; then the numbers stay here and this
paragraph is dropped.
Written: 2026-12-11, before any measurement of the measurement.

## Where the figure of 1 in a hundred comes from

The resolution of the declaration, 1 in a hundred of the base's count, rests on one reading made on another machine
with another tool, not on this measurement. The reading is the project architect's of 2026-12-08, kept with the work of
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
there'. The NUC is an i7-6770HQ (`research/nuc-fast-check-measured.md`), a processor with one kind of core, so the generic
event exists there; that the counter opens for the runners' user on the NUC is not yet seen (the first run of the
measurement shows it, and a counter that cannot be opened is a fault named below).

## The question

Does the measurement count the user-space instructions of the named test's own process tree, and nothing else, so that the
ratio of the candidate's count to the base's is the change's own effect within the resolution?

## The comparisons and the results that reject it

Each is run on the NUC through `run_tests` with `measure: test-instructions` after the declaration is on main, with
`tests=` of at least two tests of the work's choosing that make no random choice.

1. Noise. Each named test, over at least 12 rounds of one run: the twin's ratio to the base has its 95% interval within
   1 in a hundred of 1. Rejected if the interval of any test is wider: then 1 in a hundred is the wrong resolution,
   and it is changed to what the intervals give, with these numbers written below.
2. A known amount. A commit that adds to one of the named tests a loop of N iterations of a body whose instructions,
   read from the compiled loop (`objdump`), are known, run as the candidate against its parent as the base. Rejected if
   the candidate's added count differs from N times the body's instructions by more than 10%.
3. What is not the test's. A program that only exits, named as a test of a stand-in test program, and, beside it, the
   count of the start of the Python that runs the tool. Rejected if the exit-only program counts 1 million
   instructions or more, or more than a tenth of the Python start's count: the runner's own work would then be counted.

Also rejected, as a fault and not a result: a counter that cannot be opened on the NUC (the run fails and says the error;
the work stops and asks the owner), a name that no command is recorded for, and a slice whose prepare phase did not
record exactly one command for each piece.

## The NUC's numbers

Not yet measured. The first work to run the measurement fills in this section: the date, the commit, the run, each test's
twin interval, the known loop's predicted and measured count, the two start counts, and the seconds a round took (`took`),
which should be about the test's own time, since a round starts no Cargo and no nextest.
