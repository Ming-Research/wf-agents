# The cold build of the tests and of the lint, before and after PR699

Whom it serves: the plan of #947, which is to bring the compile time of this repository's CI back to what it was before
PR699 merged, and the works that carry that plan out. It is kept while a later change still cites its numbers.

The cold build is every member of the workspace compiled again from its start, with no incremental cache, the
third-party crates kept built, on every core (`docs/fast-checks.md`, How time is counted, 8). It is not a build from
nothing, which compiles the third-party crates too.

Each claim says how it is known: (measured) by a run named beside it; (read) from a file or a record named beside it;
(inferred) worked out, with how it could be confirmed.

## What was known before anything was measured here

Read from the cargo timing pages an earlier study made on the build machine (the 14900K, 32 processors) on 8 December
2026, one run of each: main at 89b6aa407, the commit before PR699, against PR699's head. The study timed the cold
build of the workspace, the job `test`'s build and the job `lint`'s clippy started three seconds apart on the machine,
which no other job ran on. Its pages are not in this repository.

| | 89b6aa407 | PR699's head |
|---|---|---|
| The tests' build, seconds by the clock | 29.2 | 34.9 |
| The same, the seconds of its 61 units added | 123.05 | 151.33 |
| The lint's clippy, seconds by the clock | 20.9 | 24.9 |

In both the build ends on one chain of units, each of which waits for the one before it. For the tests at PR699's head:
`decide` (its metadata ready at 2.46 s), `flow` (7.75), `engine` (8.04), `driver` (12.74), `service` (13.78),
`carry_base` (built at 15.08), and then carry's library with its tests, 19.82 s alone, to 34.90. A second chain ends
2.9 s earlier: `web`'s library, 12.29 s from 13.78 to 26.07, and then web's test program to 32.02 and the program's own
tests to 30.12.

## The questions, each written before its run

Runs 1 to 3 were made before the measurement `cold-build` was declared, by a script of this record's,
`research/cold-build-measured/cold_build.py` (removed once the measurement was declared; it is in the commit
367f78c54), run by the measure workflow on the NUC (4 cores, 8 threads, no other job) in place of `rust-build`: the
commit measured is made only for the run, with the tree of the commit in question and a `measure/rust-build` that hands
a request beginning with `cold=` to the script. Its parent is the commit to compare with, so that the engine, which
takes the newest commit of main a commit holds as its base, times that commit as the base and a second checkout of it
as the twin. In each round each side removes what it built of every member of the workspace and builds again, on every
processor, with no cache inside a crate: the cold build, as the measurement builds it. Their tables differ from the
measurement's in three columns: `total` is the build's seconds by the clock, which the measurement calls `clock`;
`compiling` is the processor seconds of every rustc of it, its links included, which the measurement parts into
`compiling` and `linking`, so `linking` is 0 here; and a library's metadata second, `m_lib_`, was read from Cargo's
timings page, where the measurement reads when rustc wrote the metadata file. `units.py` and `chain.py` read both kinds
of table: the clock from `clock`, or from `total` where a table has no `clock`, and the processor seconds from
`compiling` and `linking` together.

The NUC has 8 threads where the build machine has 32, so a build there is held by the processor more than by the chain
of crates: `total` on the NUC follows the work done, and says little of how long the chain is. What the chain costs on
the build machine is still worked out from the study's pages (inferred): the build machine's clock is measured in "The
baseline" below, but no chain has been worked out from its units.

1. Is the cold build of the tests slower at main (3233db431) than at 89b6aa407, and by how much, in `total` and
   in `compiling`? The comparison: base 89b6aa407, candidate the tree of 3233db431. Expected from the study: `compiling`
   higher by 20 to 30 in a hundred, `total` by about as much. The claim that it got slower is rejected where the
   interval of `total`, candidate over base, holds 1 or lies under it.
2. The same for the lint's clippy. Expected: higher by 15 to 25 in a hundred.
3. How much of it came with PR699 itself, and how much with the thirteen merges after it? The comparison: base
   89b6aa407, candidate the tree of 319d1f80e. Expected: `compiling` higher by 19 to 23 in a hundred, as the study
   counted instructions and unit seconds.
4. What is the most that can be saved by no longer compiling a library a second time for the few tests in its sources?
   The comparison: base 3233db431, candidate the same with `test = false` for the libraries of `web`, `driver`,
   `service`, `store`, `flow`, `work`, `engine` and `context`, whose tests in their sources are then not built. It is a
   bound, not the saving: the tests moved to a test program would still be compiled there. Expected from the study's
   page, where those eight units are 34.6 of the 151.3 unit seconds: `compiling` lower by 18 to 25 in a hundred. The
   way is not worth a work of its own where `compiling` falls by less than 10 in a hundred.
5. Does this toolchain's rustc take `-Zthreads`, the switch of its parallel front end? Each row says so (`zthreads`).
   Where it refuses, as a stable rustc should, the front end of one crate stays on one thread, and only smaller crates
   shorten a chain.
6. Written after run 1, which showed that the build ends with carry's library with its tests, 37 s by the clock on the
   NUC and no longer than before PR699: how much of that unit is the tests of carry's host on GitHub
   (`crates/carry/src/host/github`), which no test outside the module uses? The comparison: base 3233db431, candidate
   the same without the five declarations `mod tests;` under `host/github`, so that their 22,502 lines of tests, of the
   35,458 in carry's sources, are not built. Expected, from run 1's 22.9 processor seconds for carry's library alone
   and 54.5 with its tests: the unit falls to about 34 processor seconds and from 37 to about 24 by the clock. Making
   the host a crate of its own is not worth a work where the unit's seconds by the clock fall by less than a quarter.

## What was measured

Each run is one slice of six rounds of the measure workflow on the NUC; an interval is the engine's, at 95 in a
hundred, of the median of the ratios round by round; the twin is a second checkout of the base. The tables are in
`research/cold-build-measured/`, and `units.py` and `chain.py` there print what is quoted from them.

| Run | Compared | `total`, s by the clock | `compiling`, processor s | Twin, `total` |
|---|---|---|---|---|
| 1, tests ([48905405895](https://github.com/Ming-Research/wf-agents/actions/runs/48905405895)) | 89b6aa407, then main at 3233db431 | 61.42, then 74.14: +15.2 to +22.1 | 382.44, then 460.87: +19.7 to +21.7 | -0.9 to +0.7 |
| 2, lint ([48911406734](https://github.com/Ming-Research/wf-agents/actions/runs/48911406734)) | the same | 33.36, then 38.15: +11.4 to +16.6 | 129.44, then 150.51: +14.2 to +17.8 | -1.7 to +2.2 |
| 3, tests ([48913345073](https://github.com/Ming-Research/wf-agents/actions/runs/48913345073)) | main at 403437fb1, then the same without the tests of carry's host on GitHub | 71.13, then 66.27: -10.2 to -5.5 | 465.76, then 454.63: -3.9 to -0.9 | -3.4 to +4.3 |

Tables: `tests-3233db431-against-89b6aa407.csv`, `lint-3233db431-against-89b6aa407.csv`,
`tests-without-host-tests-against-403437fb1.csv`.

Question 1 (measured, run 1). The cold build of the tests is slower at main: by 20.7 in a hundred by the clock
at the medians, and by 20.5 in processor seconds. Every side compiled 61 units and no third-party crate.

Question 2 (measured, run 2). The lint's clippy is slower by 14.4 in a hundred by the clock and 16.3 in processor
seconds, a little under what was expected.

Question 3 (not run). The sources say it instead (read, `git diff --shortstat` over each crate's `src`): PR699 added
17,328 lines to `driver` and took 1,743 away, `web` 18,751 and 2,527, `decide` 7,253 and 985, `flow` 1,838 and 114; the
thirteen merges after it, to 3233db431, added 875, 1,182, 128 and 152 lines to them. The study counted 19 in a hundred
more instructions at PR699's head, and run 1 found 20.5 in a hundred more processor seconds at 3233db431.

Question 4 (measured, run 1, with no run of its own). Run 1 gives each unit's processor seconds, so the bound is read
from it: the eight libraries built a second time with their tests take 34.48 (`web`), 33.09 (`driver`), 8.50 (`store`),
8.12 (`service`), 7.00 (`flow`), 5.31 (`work`), 3.30 (`context`) and 2.04 (`engine`), 101.8 of the 460.9 processor
seconds, 22.1 in a hundred, of which `web` and `driver` are 67.6, 14.7 in a hundred. The expectation was written on a
wrong count: these libraries do not hold few tests in their sources. Counted afterwards (read, by a script over the
sources: files named `tests.rs` or under `tests/`, and `#[cfg(test)] mod name { .. }` bodies), `web` holds 12,848 lines
of tests in its sources with 188 tests, `driver` 17,120 with 333, and the program `wf-agents` 7,830 with 181. So the
bound is that of moving about 30,000 lines of tests of `web` and `driver` into their test programs, the move
`docs/fast-checks.md` (principle 5) withdrew and decision
the-carriers-modules-that-use-nothing-above-them-are-a-crate-beneath-carry records as turned down for `carry`.

Question 5 (measured, every row of every run). `zthreads` is 0: rustc 1.99.1 refuses `-Zthreads`.

Question 6 (measured, run 3). The run stood on main at 403437fb1, which had moved on from 3233db431. A first candidate
did not compile, since a test module in `host/github/fast.rs` uses a helper of the modules taken away
([48910229131](https://github.com/Ming-Research/wf-agents/actions/runs/48910229131)); the candidate measured also leaves
that module out. One file of the 22,502 lines stayed in the build, `host/github/tests/fake.rs` (1,333 lines), which
`host/github.rs` names by a `#[path]` of its own, so 21,284 lines were not built. Carry's library with its tests fell
from 59.15 to 45.28 processor seconds and from 41.71 to 31.80 s by the clock, 24 in a hundred: less than the 34
processor seconds and 24 s expected, and just short of the quarter written as the line. The build as a whole fell by
6.8 in a hundred, to 66.27 s, and no longer ends with carry: it ends with web's test program. The same candidate was
not measured for the lint: clippy refuses the helpers the tests taken away no longer use
([48916693588](https://github.com/Ming-Research/wf-agents/actions/runs/48916693588)).

Where the processor seconds of the tests' build went between 89b6aa407 and 3233db431 (measured, run 1; `units.py`),
by package, its library, its library with its tests and its test program together: `web` +23.0, `driver` +22.6,
`decide` +6.8, `wf-agents` +6.7, `store` +4.5, `flow` +3.9, `service` +3.9, `context` +3.0, `carry` -0.6. By kind of
unit: the libraries 118.7 to 145.3, the libraries with their tests 160.4 to 194.4, the test programs 88.4 to 104.6, the
program 14.5 to 15.4. Carry's library with its tests, the last unit of the build, took 55.57 processor seconds before
and 54.49 after: the study's 17.53 s and 19.82 s for it were one run each on a machine whose processors are of two
speeds, and this measurement does not confirm that it grew.

No crate costs more for a line than it did: `decide` went from 6,321 lines to 12,697 and from 4.78 to 8.97
processor seconds, and `driver`'s library from 12.30 to 19.45 as its sources went from 28,346 lines to 44,480. What grew is the code, and
in `web`, `driver` and the program each added line is compiled twice.

## The chain (inferred)

`chain.py` works out, from a table and the manifests, when the build would end were there a processor for every unit
that can start. It is a model: the units' seconds were measured with eight threads busy. It gives 60.1 s for 89b6aa407
(the clock gave 61.4), 66.3 for 3233db431 (74.1), 69.1 for 403437fb1 (71.1) and 64.8 for the candidate of run 3 (66.3).

| The second each is ready at | 89b6aa407 | 3233db431 |
|---|---|---|
| `decide`'s metadata | 2.6 | 4.0 |
| `flow`'s metadata | 9.0 | 11.3 |
| `driver`'s metadata | 15.0 | 20.8 |
| `service`'s metadata | 17.3 | 23.6 |
| `carry_base` built, from which carry's library with its tests starts | 22.2 | 29.1 |
| carry's library with its tests ends | 60.1 | 66.3 |
| web's test program ends | 50.1 | 63.3 |

So the chain to carry's last unit is 6.9 s longer at its start and the unit itself no longer; the chain through `web`
is 13.2 s longer and ends 3 s before carry's. Run 3 confirms the second chain by measurement: with carry's unit 10 s
shorter the build ended with web's test program.

On the NUC the build keeps 6.2 threads busy on average at both commits (382.4 over 61.4, and 460.9 over 74.1), of the
eight it has: it is held by the processor as much as by the chain. A change that only lets units run side by side can
therefore not bring the NUC's clock back to 61.4 s with 460 processor seconds to spend. On the build machine, where the
study saw at most 13 units at once on 32 processors, it can. The build machine's table is in "The baseline" below: there
the build kept 6.1 processors busy on average at 89b6aa407 (142.37 processor seconds over 23.28 by the clock) and 6.5 at
3a689c173 (175.89 over 27.22), of its 32. No chain has been worked out from its units, so which of the two it shows is
not settled here.

## What the engine's own records say of real requests (read)

The full workflow's jobs that passed, in the five days before PR699 merged and from then to 12 December, by

```sql
SELECT j.name, j.millis, j.created_at, t.work FROM timed_jobs j JOIN timed t ON t.work=j.work AND t.at=j.at
WHERE t.workflow='ci.yml' AND j.name IN ('test','lint') AND j.passed=1
  AND j.created_at BETWEEN 1796336448000 AND 1797200448000 ORDER BY j.created_at
```

`test` took a median of 32 s in 61 jobs before (the middle half 24 to 47) and 37 s in 13 jobs after (30 to 54); `lint`
15 s in 81 jobs before and 12 s in 20 after. These jobs build in the work's own directory with the compiler's cache,
and what each compiles follows what its work changed, so the two medians are not told apart by this.

The fast workflow's compile steps on the build machine, single-thread seconds at the mean, for runs that stood on a
commit of main before PR699 and after it (`timed_steps` joined to `timed` by `reading`, `command='rust'`,
`step='compiling'`, grouped by `unit` and by `base_time < 1796768448000`): `decide` 1.15 in 155 runs, then 2.05 in 36;
`driver` 2.02 in 492, then 3.12 in 102; `web` 5.10 in 225, then 6.54 in 68; web's library with its tests 4.45 in 79,
then 6.20 in 35; the program with its tests 1.63 in 339, then 3.03 in 40. Carry's library with its tests is the unit
these runs compiled most and at the highest cost: 446 times at a mean of 9.71 s before, and 30 times at 13.77 s after.

## What follows

- The time is not brought back by removing a fault of one crate: there is none. It comes back only by compiling less,
  or by compiling more at once.
- Compiling less: the only large part found is the second compile of a library for the tests in its sources, bounded
  at 14.7 in a hundred for `web` and `driver` (question 4). It lowers the processor seconds and not the chain: the tests
  moved to web's test program would start only when web's library is built, at the end of the longer chain.
- Compiling more at once: carry's last unit is the place (run 3), and after it web's chain. A front end on several
  threads is not to be had from this toolchain (question 5), so only smaller crates do it.
- The build machine's own clock is measured below, with its other jobs held off; no chain has been worked out from its units.

## The baseline (measured)

### The NUC

The declared measurement's own tool (`ci/measure_cold_build.py`, through `ci/whole_rebuild.py --cold`) timed the same
comparison as runs 1 and 2, before it was declared on main: on a commit made only to be measured, whose tree is main at
060cf7b62 with #947's change (which changes no Rust code outside carry's test program `all`) and whose parent is
89b6aa407, its `measure/rust-build` handing a request that begins with `piece=` to `measure/cold-build`. Both ran on the
NUC with the scratch directory in memory (`/dev/shm`), as the measure workflow then kept it; it has since moved to the
runner's temporary directory on the disk (`research/rust-build-scratch-measured.md`), which a later run may show in the
clock. The tables are `tests-060cf7b62-against-89b6aa407.csv` and `lint-060cf7b62-against-89b6aa407.csv`; `units.py`
prints the medians. The intervals are the engine's, of `total`, every processor second of the build with Cargo's own.

| The cold build | Run | 89b6aa407 | main at 060cf7b62 | `total`, interval |
|---|---|---|---|---|
| Of the tests, processor seconds | [48925125408](https://github.com/Ming-Research/wf-agents/actions/runs/48925125408), 6 rounds | 382.28 | 471.52 | +22.59 to +26.64 |
| Of the tests, by the clock | the same | 61.63 | 75.38 | |
| Of the lint, processor seconds | [48929530921](https://github.com/Ming-Research/wf-agents/actions/runs/48929530921) and [48931027083](https://github.com/Ming-Research/wf-agents/actions/runs/48931027083), 12 rounds | 128.70 | 153.89 | +18.76 to +20.87 |
| Of the lint, by the clock | the same | 33.53 | 39.16 | |

The base's medians are within 0.6 in a hundred of runs 1 and 2 (382.44 and 129.44 processor seconds), and each
library's metadata second, counted from its unit's begin, is within 4 in a hundred of what Cargo's timings page gave in
run 1 (`web` 18.41 against 18.31, `carry` 12.34 against 12.29, `flow` 6.21 against 6.44, `driver` 5.34 against 5.28,
`decide` 2.60 against 2.60): the time of the metadata file is when the crates that use the library may begin. The base,
which has no `repo_flows`, writes its columns as 0.

### The build machine, the 14900K

The declared measurement `cold-build-ci` ran one request per piece on the build machine, the 14900K
(`timed_jobs.machine`, measured). Each request named a commit made only to be measured, `0a930d97`, whose tree is that
of 3a689c173 and whose parent is 89b6aa407 (read from Git).

The baseline is the cold build at 3a689c173, the version #947 merged (PR771): its column in the table below, and the
figures a later comparison is made with. 89b6aa407, main before #947, is measured beside it as the base. Each piece has a
third side, a twin: the base measured again in the same run, so that its interval shows how much one run swings. The
intervals are the engine's: each side's ratio to the base, round by round, at 95 in a hundred, given here as percentages
off the base.

Each piece ran one slice of six rounds, and no second one: `timed` holds slice 0 alone for each run (measured). The lint's
machine turn finished, with a start (`machine_holds`, how = finished, measured). The tests' row in `machine_holds` has
an ask and an end but no start. The `run_tests` result for `cold-build-ci` with `arguments=piece=tests` names run
48944087457 and reports that its runs were already on the machine when asked for, so they took no machine turn; its
`measurement.csv` has 18 rows with `piece=tests`. The result for `arguments=piece=lint` names run 48943210136; its CSV
has 18 rows with `piece=lint`. These results establish the run-to-piece pairing (measured by the two `run_tests`
results). The missing start agrees with the tests result, so the tests piece has no machine turn in the engine's records,
and 'each turn finished' does not cover it. The same two results report that the clock decided each piece at its first
look, with the baseline higher and the twin's interval holding the base.
The tables are `tests-3a689c173-against-89b6aa407-14900k.csv` and
`lint-3a689c173-against-89b6aa407-14900k.csv` (measured by the engine; each row is one build); `units.py` prints their
clock medians, 23.28 and 27.22 for the tests, 14.49 and 16.81 for the lint.

| The cold build, 14900K | 89b6aa407 (base) | twin | 3a689c173 (baseline) | baseline over base | twin over base |
|---|---|---|---|---|---|
| Of the tests, processor seconds (`total`) | 142.37 | 142.34 | 175.89 | +22.48 to +24.33 | −0.29 to +0.70 |
| Of the tests, processor seconds (`compiling`) | 132.55 | 132.83 | 162.59 | +21.68 to +23.65 | not given |
| Of the tests, by the clock | 23.28 | 23.27 | 27.22 | +11.70 to +17.75 | −4.62 to +0.75 |
| Of the lint, processor seconds (`total`) | 50.76 | 50.88 | 61.52 | +21.04 to +22.43 | −0.18 to +0.91 |
| Of the lint, processor seconds (`compiling`) | 50.20 | 50.28 | 60.90 | +21.19 to +22.68 | not given |
| Of the lint, by the clock | 14.49 | 14.51 | 16.81 | +15.48 to +16.47 | −0.10 to +0.51 |

The medians are over 6 rounds. 3a689c173 has 60 units in the tests' build where 89b6aa407 has 58, and 66 in the lint's
where it has 63. For the tests, 3a689c173's linking is +32.45 to +45.11 in a hundred over the base, and the twin's linking
does not hold the base (−4.26 to −0.02), so linking differs even between two runs of one commit. Linking and compiling
are reported and not judged; only the clock decides.

So on the 14900K the cold build at 3a689c173 is 12 to 18 in a hundred slower by the clock than at 89b6aa407 for the
tests, and 15 to 16 for the lint. The commits measured on the two machines differ (`060cf7b62` on the NUC, `3a689c173`
here), so the rise in processor seconds for the tests, 23 in a hundred on the NUC and 24 here, compares two numbers and
is not one measurement.

Both job logs show that the machine was quiet when timing began. [Machine time](#machine-time)

#### Machine time

The W994 rows in `timed_jobs`, joined to `timed` by `work` and `at`, give each full `measure` job's start as
`created_at + queued_millis` and its end as the start plus `millis`. The times below are in milliseconds since 1970
(measured).

| Piece | Run | Started | Ended | Full job (s) |
|---|---|---:|---:|---:|
| lint | [48943210136][14900k-lint] | 1797057898000 | 1797058369000 | 471 |
| tests | [48944087457][14900k-tests] | 1797058486000 | 1797059210000 | 724 |

[14900k-lint]: https://github.com/Ming-Research/wf-agents/actions/runs/48943210136/job/150532875210
[14900k-tests]: https://github.com/Ming-Research/wf-agents/actions/runs/48944087457/job/150535692028

The lint job ended 117 seconds before the tests job started, so their timing steps did not overlap (read from the job
windows). Each full job includes checkout, preparation, the gate wait and timing, cleanup and upload (read from
`.github/workflows/measure.yml` at `0a930d97`). The job duration gives an upper bound on the time spent in the timing
step. Subtracting the gate wait still leaves the other steps in the total.

The engine's lint turn began at 1797057764012 ms and ended at 1797058376735 ms (`machine_holds`, measured). It spans
612.7 seconds and began 132 seconds before the job was created. The lint's `run_tests` result reports zero seconds of
engine wait for that turn. The tests' `machine_holds` row records an ask at 1797059009349 ms and an end at
1797059221860 ms. Its missing start agrees with the tests' `run_tests` result, which reports no engine turn. The tests'
hold duration is unknown.

The `Time the measurement` job logs list `ARGUMENTS`, which independently confirms each run's piece. The logs show
when the gate reported a quiet machine on 12 December 2026.

- For `ARGUMENTS: piece=lint`, the gate logged `measure-gate: the machine is quiet after 23 s of waiting; timing begins`
  at 06:48:03 UTC. [Lint job][14900k-lint]
- For `ARGUMENTS: piece=tests`, the gate logged `measure-gate: the machine is quiet after 0 s of waiting; timing begins`
  at 06:59:16 UTC. [Tests job][14900k-tests]

The study of 8 December read 29.2 for the tests and 20.9 for the lint by the clock at 89b6aa407 (in "What was known
before anything was measured here"). This run reads 23.28 and 14.49, which is 20 and 31 in a hundred less. The study's
pages are not in the repository, so the reason is not known.

The tests' twin clock interval, −4.62 to +0.75 in a hundred, extends beyond the declared resolution of 3 in a hundred
(`wf-agents.toml`). The lint's interval of −0.10 to +0.51 lies within it. Each interval comes from one twin.

Main has moved on from 3a689c173. The main the branch holds, 22f840cae, is nineteen commits after it, and 162 Rust files
differ between the two (`git diff --name-only 3a689c173 22f840cae -- '*.rs'`; measured by git). Earlier mains: 7e9b0b3dd
was twelve commits after 3a689c173 with 104 Rust files differing, 6ab8acf33 ten with 81, d8f418510 nine with 77,
aea94add7 eight with 68, and d3c8a0870 three (PR772, PR773 and PR768).
`git rev-list --count 3a689c173..<main>` gives the commit count for any later main.
So the baseline is not the cold build of that main: a tree on a newer main carries those changes too.

A later work measures its own tree the same way, by the declared measurements: a commit made only to be measured, with
the work's tree and a parent it names (`git commit-tree <tree> -p <parent>`, never on the work's branch), and a request of
`run_tests` naming `cold-build` or `cold-build-ci` on it, with `arguments` `piece=tests` or `piece=lint`. The engine uses
the commit's Git merge base with the project's fetched main (`crates/carry/src/host/github/fast.rs`, `base_read`).
Choose a parent that is an ancestor of main and check that `git merge-base <commit> origin/main` prints the intended
base. A synthetic commit with `0a930d97` as its parent would still use `89b6aa407`, the merge base of `0a930d97` and
`origin/main` (checked with Git).

Each run times its base beside the work's tree. Read the change from that run's interval. The NUC table above used a
scratch directory in memory and the build machine used one on disk.
