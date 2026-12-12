# Testing

Where this repository's own tests are built and how its crates are cut so that a request of them compiles little, which files are the project's test paths, how the tests are divided into those run before every merge and those run every night, when the full workflow runs for a pull request, what it measures each night, what an agent may measure of its build, what the tests of several crates take from one crate, and why no measurement counts a test's instructions.

### decision nightly-tests-are-groups-run-before-a-merge-only-where-it-touches-them
The tests of the groups in `.config/nightly.toml` run every night on main and before a merge only where the change touches what the group reads; every other test runs before every merge.
- replaced: Running every test before every merge was on main; the owner changed it, because the tests' time grew too fast with nothing before the merge to stop a slow test being added, and a test that is slow and needed all the same can run at night.
- rejected: an agent proposed marking each test itself (`#[ignore]`, a vitest tag) with a second table from group to paths; the owner rejected it, because nextest's filtersets cannot see why a test is ignored, so the table must be kept in step, and an ignored test is not run when named.

### decision a-new-test-over-the-line-in-three-readings-fails-the-merge-check
The check before a merge runs again by name, twice, each test new to the project that took longer than the declared limit in the full workflows, and fails the work where all three readings are over.
- replaced: Judging no single test's time before the merge was on main; the owner changed it, because the tests' time rose 66% in a week, and four of the works that added the most had nothing before the merge to stop them (data: `research/new-tests-over-the-line-measured.md`).
- rejected: an agent proposed failing a new test on one reading over the limit; the owner rejected it, because a reading swings to 4 to 7 times the test's median, so 5.6 of 52 merges would be sent back on the swing alone, against 1.2 with three (data: `research/new-tests-over-the-line-measured.md`).

### decision a-nightly-test-is-not-judged-by-the-limit-of-the-merge-check
This repository's full workflow lists the tests of the nightly groups in `rust-nightly-tests.txt` and `page-nightly-tests.txt`, and the check before a merge does not judge their time.
- rejected: an agent proposed judging every new test by the limit, a test of a nightly group too; the owner rejected it, because a slow new test could then not be put straight into the group: it would first have to be made faster, and the group could take only tests the merged checks have.

### decision a-pull-request-outside-the-engine-runs-the-full-workflow-once
A pull request not made by the engine runs the full workflow once, when opened as ready or made ready for review, and again each time it is made ready again; pushes run nothing.
- replaced: Running the full workflow on each push of a pull request outside the engine was on main; the owner changed it, because 83 of the 240 runs for 100 such merges were superseded or cancelled, which with 24 reruns is 14% to 18% of the 612 full runs counted.
- rejected: an agent proposed that the engine check and merge these branches in its own turn, running the full workflows once on the commit to merge; the owner rejected it, because it needs a new entry in the engine, and each merge would wait for a turn and a check of 5 to 10 minutes.

### decision a-work-has-a-checkout-and-a-build-of-its-own
Each work's jobs build in a checkout of its own, cloned by the file system from main's whole build (the job stops where it cannot clone) and seen at one path in a box; one job runs all the Rust tests.
- replaced: A checkout and a build of each runner's was on main; the owner changed it, because works land on runners at random, and a run on a runner that last built another work compiled a median of 44 s, against 11 s for the same work (data: `research/build-per-work-measured.md`).
- replaced: Hard links, a list of the files copied instead and a check after the fact was on main; the owner changed it, because the list was found by trial and may miss files under another tool version, and the check found a write too late; the file system's copy on write should keep works apart.
- replaced: The Rust tests split over three jobs was on main; the owner changed it, because all three run on the one machine and each compiles every test binary, 133 s together against 67 s for the longest (data: `research/build-per-work-measured.md`).
- rejected: an agent proposed that the three jobs share one compile; the owner rejected it, because it is a stopgap beside a build of each work's own.
- rejected: an agent proposed starting a new work's directory from main's third-party crates alone; the owner rejected it, because its first request then cost 142 s against 1 to 5 s for each later one (data: `research/build-per-work-measured.md`).

### decision after-a-merge-main-takes-the-build-its-check-made
After a merge, main's directory for each role becomes the merged work's, a lot's last, that its full check built at the merged tree, kept to what main's job makes; where none is, main builds again.
- replaced: Main's build compiling each merge again was on main; the owner changed it, because it compiled again the change the check had just built: 321 processor seconds for the tests and 50 for the lint after one merge (data: `research/build-per-work-measured.md`).

### decision the-carriers-modules-that-use-nothing-above-them-are-a-crate-beneath-carry
The crate `carry_base` beneath `carry` holds the modules of the carriers that, with their tests, use nothing of the carriers outside it, and `carry` names its public modules again as its own.
- rejected: an agent proposed moving the tests out of carry's source files into a test program of their own; the owner rejected it, because 454 private items would have become public and the whole rebuild fell by only 5 in a hundred (data: `docs/fast-checks.md`).

### decision a-test-module-is-a-test-path-by-its-name
A test module is a test path if it is named `tests.rs` or lies under a `tests/` directory; the test every_test_module_is_a_declared_test_path fails on any other.
- rejected: an agent proposed the engine take test modules from their `#[cfg(test)]` attribute; the owner rejected it, because that is a new mechanism in the engine (principle solve-within-the-design-first).
- rejected: an agent proposed listing each new test module in the declaration; the owner rejected it, because each new module would then need the owner's yes on a protected file.
- replaced: a `#[cfg(test)]` module that took build-script code by a `#[path]` attribute was on main; the owner changed it, because the rule keeps only the names, so a test file includes that code with `include!` instead.
- rejected: an agent proposed amending principle solve-within-the-design-first to allow a listed exception to the name rule, deleted once the modules are renamed; the owner rejected it, because a list would return and the exception could stay long, and the rule keeps only the names.

### decision the-test-module-check-is-a-test-of-its-own
The test-module check reads each source's tokens, stops on one it cannot read or an unread `mod`, and checks each `mod name;` in a test context; inline `#[cfg(test)] mod` bodies are not checked.
- rejected: an agent proposed one test that checks both the default reasons and the test modules; the owner rejected it, because one name would carry two meanings (principle one-name-one-meaning).
- rejected: an agent proposed a separate test with its time limit raised for it alone; the owner rejected it, because the limit would then change for every new test, or one test would be an exception to the rule (principle solve-within-the-design-first).
- rejected: an agent proposed amending principle one-name-one-meaning to let one test check both claims until the rename; the owner rejected it, because the name should say one thing and the principle stays as it is.
- rejected: an agent proposed parsing only the sources whose test modules carry an attribute, which leaves gaps (modules in inline test modules and test fn bodies are unchecked); the owner rejected it, because every `mod name;` in a test context must be checked, even in an inline test module.
- rejected: an agent proposed prefiltering only the test-path sources that hold a `#[path]` module; the owner rejected it, because it saves at most an estimated 0.03 s, from timing probes not kept in the repository (good to about 0.04 s), and cannot guarantee the check under the limit.
- rejected: an agent proposed keeping the full check and raising the time limit of every new test to 0.25 s; the owner rejected it, because that changes the rule for all new tests, which the owner decides, and the owner kept 200 ms.
- rejected: an agent proposed running this check as a program that CI starts, outside the nextest run; the owner rejected it, because that needs new CI wiring and a change to the protected workflows.
- rejected: an agent proposed one source read shared by this check and the default-reason check, through a cache; the owner rejected it, because a memory cache cannot pass between tests (one process each) and a disk cache depends on test order, though the owner had first chosen it.
- rejected: an agent proposed parsing a source with syn as a whole when its tokens cannot be read; the owner rejected it, because the two readings would then have to keep the same result, and that path's speed would be bounded by no one.
- rejected: an agent proposed moving the inline `#[cfg(test)] mod` bodies of the sources outside the test paths, about 116 files, into test files; the owner rejected it, because it is a separate large work that changes the references and paths of each file.
- rejected: an agent proposed that the check also read those inline `#[cfg(test)] mod` bodies and fail each source outside the test paths that holds one; the owner rejected it, because 116 files would fail until the bodies were moved.

### decision a-cfg-is-read-exactly-up-to-twelve-atoms-and-a-larger-one-stops-the-guard
The guard reads whether a `cfg` holds only in test builds by a search over its distinct atoms, `test` counted; a predicate of more than twelve atoms stops the guard, which names its file.
- replaced: A test module read only by a literal `#[cfg(test)]` was on main; the owner changed it, because a module under another test-only cfg, such as `cfg(all(test, ..))`, could otherwise lie outside the test paths unseen.
- rejected: an agent proposed no bound, the search exact for any number of atoms; the owner rejected it, because the search takes two to the power of the atoms, 4.4 s at sixteen and over 9 s at seventeen (data: `docs/testing.md`).
- rejected: an agent proposed a bound of eight atoms; the owner rejected it, because every cfg of nine to twelve atoms would then have to be rewritten.
- rejected: an agent proposed a SAT solver as a new dependency, with no bound; the owner rejected it, because the guard would then depend on that dependency's result, and deciding satisfiability stays exponential in the worst case.

### decision the-names-guard-reads-only-a-literal-test-cfg
The names guard marks an inline test item only by a literal `#[cfg(test)]`, and leaves out the files the declared test names give, which the test-module check holds each test module's file to be.
- rejected: an agent proposed that the names guard read every cfg that holds only in test builds, as the module check does; the owner rejected it, because names reads text and would then need the cfg judgment, a larger change.
- replaced: The names guard read the module declarations itself from text, to leave out test files, was on main; the owner changed it, because the project defines a test file by its name and the test-module check holds that, so a second reading in names is a second way to do what one way does.
- rejected: an agent proposed one reader of the module declarations shared by the two guards; the owner rejected it, because no guard needs what it would give, the names of test modules already say it.

### decision which-files-are-test-paths
Test paths: `tests.rs` files and `tests/` directories under `crates/`, `flow/` tests, `_test.py` files, client test and fixture files. Not: `test_support`'s `src/`, runner config, other scripts.
- rejected: an agent proposed counting `test_support` as tests; the owner rejected it, because the default-reason check would then stop reading its code.
- rejected: an agent proposed counting the runners' configuration as tests; the owner rejected it, because a change to which tests run would then reach the merge without the owner's yes, these files being unprotected.
- rejected: an agent proposed taking the two new entries back out of `[tests].paths`, so these files stay out of the test paths; the owner rejected it, because a line that changes only tests must be able to change these tests, or a change to them is sent back.

### decision the-checks-of-the-four-guards-are-the-code-of-a-crate-outside-the-test-paths
The checks of the four guards are non-test code of the crate `repo_rules`, a dev-dependency of the engine; its `tests.rs` files run them, and the engine's test gives the names check its vocabulary.
- replaced: The checks of the four guards as code in test files, under the test paths, was on main; the owner changed it, because a line that changes only tests could then change what judges the code, and the party checked could loosen its own check unseen.
- rejected: an agent proposed keeping the guard files (`silent`, `names`, `third_party`, `test_programs`) in the test paths; the owner rejected it, because a change to a guard's logic would then be found only by its own tests and the merge check.

### decision the-python-test-steps-run-only-in-the-full-workflow
Ten `_test.py` files run as steps in ci.yml, only in the full workflow; `.config/nightly_groups_test.py` runs inside the carry test `the_groups_script_keeps_its_cases`.
- rejected: an agent proposed running these Python tests in the fast workflow too and naming them to `run_tests`; the owner rejected it, because the change touches the protected CI files and the test contract, and the fast workflow's extra time was not measured.

### decision the-whole-rebuild-of-each-commit-of-main-is-measured-each-night-under-the-gate
Each night this repository measures the whole rebuild at each commit main took since the last measured run, under the build machine's gate taken once, one build each, and reports its step seconds.
- rejected: an agent proposed measuring after each merge under the gate; the owner rejected it, because each merge would wait for the machine to empty, ten-odd to fifty-odd times a day, and would build from nothing or keep an 8 GB build directory, and need a report of its own for failed runs.
- rejected: an agent proposed only the `rust-build` measurement an agent asks for; the owner rejected it, because the merge that makes the whole rebuild grow must be named without anyone watching.
- rejected: an agent proposed measuring each commit twice under the gate and taking the smaller; the owner rejected it, because a unit that swings draws its own line from its own history, and twice would double the gate's hold (data: `research/whole-rebuild-per-merge-measured.md`).

### decision the-cold-build-is-measured-under-the-gate-on-the-build-machine
The tests' and the lint's cold build is the measurement `cold-build-ci`, which times it on the build machine under the machine's gate; no measurement of this project runs on the NUC.
- rejected: an agent proposed measuring the cold build on the NUC alone; the owner rejected it, because the build machine's clock would be worked out from each crate's seconds, and one such estimate gave 24 s where 31.8 s were measured (data: `research/cold-build-measured.md`).
- replaced: `cold-build` on the NUC beside `cold-build-ci` was on main; the owner changed it, because the NUC is kept for measuring the Whitefoot compiler's optimizations, this project almost never needs to measure its speed, and its measurements queued there for hours held Whitefoot's work back.

### decision tests-take-the-repositorys-deliver-flow-compiled-once-from-one-crate
The tests take the repository's deliver flow, compiled once for a process, and the root flows derived from it from the crate `repo_flows`; its tests hold the derived flow equal to a compiled one.
- rejected: an agent proposed a cached helper in the tests of each crate that uses the flow, each deriving its own home; the owner rejected it, because the derivation and its guard test would stay in 5 to 8 copies that drift apart.

### decision no-measurement-counts-a-tests-instructions
No measurement this project declares counts a test's instructions, and no probe in the tested programs does; `measure/test-instructions` is kept, and nothing runs it.
- rejected: an agent proposed counting them with a probe in the tested programs' allocator, run through `run_tests` on the 14900K; the owner rejected it, because the 14900K is a virtual machine that gives no counter, and the count belongs on the NUC, by a measurement the engine declares.
- replaced: The measurement `test-instructions` on the NUC was on main; the owner changed it, because the NUC is kept for measuring the Whitefoot compiler's optimizations, this project almost never needs to measure its speed, and its measurements queued there for hours held Whitefoot's work back.
