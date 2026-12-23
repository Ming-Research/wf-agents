# Testing

Where this repository's own tests are built and how its crates are cut so that a request of them compiles little, which files are the project's test paths, how the tests are divided into those run before every merge and those run every week on main, which of them run beside a fast request, how a named page test is run, which tests are new and held to the limit of one test's time, when the full workflow runs for a pull request and what it judges there, what it measures each night, what an agent may measure of its build, what the tests of several crates take from one crate, how a test's instructions are counted, and how the page's copy of the engineer flow is kept.

### decision nightly-tests-are-groups-run-before-a-merge-only-where-it-touches-them
The tests of the groups in `.config/nightly.toml` run every week on main and before a merge only where the change touches what the group reads; every other test runs before every merge.
- replaced: Running every test before every merge was on main; the owner changed it, because the tests' time grew too fast with nothing before the merge to stop a slow test being added, and a test that is slow and needed all the same can run at night.
- rejected: an agent proposed marking each test itself (`#[ignore]`, a vitest tag) with a second table from group to paths; the owner rejected it, because nextest's filtersets cannot see why a test is ignored, so the table must be kept in step, and an ignored test is not run when named.

### decision the-oldest-git-is-tested-before-every-merge
The full workflow runs the tests of `carry` and `carry_base` on the minimum git that `docs/installing.md` names, before every merge.
- replaced: Running the git tests only on the runner image's git was on main; the architect changed it for the owner, because the minimum rested on reading git's source alone (data: `research/ci-oldest-git-and-flow-texts-measured.md`).

### decision the-guards-of-defaults-run-beside-a-fast-request-that-names-a-test-of-their-kind
A fast request that names a Rust or a page test also runs the guard of defaults of its kind, listed under `requests` in `.config/nightly.toml`; the engine says each unnamed test that failed.
- replaced: A fast request running only the tests and checks it names was on main; the architect changed it for the owner, because the mistake is found during the work, so the extra round at the merge check goes away, at about 1.2 or 1.5 seconds a request (up to about 17 seconds a work).
- rejected: an agent proposed a separate check the engineer names, like lint; the architect rejected it for the owner, because a request runs only what it names, but only whoever names it gets it (about 47% of works run lint), so most extra rounds stay, and a separate job costs 40 seconds or more.

### decision the-pages-source-guard-reads-typescripts-own-syntax-tree
The page's source guard is a page test whose three rules share one walk of the syntax tree TypeScript parses for each script.
- replaced: Running the three rules through ESLint was on main; the architect changed it for the owner, because turning the tree into ESLint's and analysing scopes took most of the time (data: `research/page-guard-and-old-numbering-test-measured.md`).
- rejected: an agent proposed a faster parser behind ESLint; the architect rejected it for the owner, because the guard would still pay for ESLint's tree and scope analysis (data: `research/page-guard-and-old-numbering-test-measured.md`).
- rejected: an agent proposed a Rust rewrite; the architect rejected it for the owner, because it would add Rust dependencies and fast requests that name only page tests would stop running the guard.

### decision a-new-test-over-the-line-in-three-readings-fails-the-merge-check
The check before a merge runs again by name, twice, each test new to the project over the declared limit in the full workflows, read in its place as there, and fails the work where all three are over.
- replaced: Judging no single test's time before the merge was on main; the owner changed it, because the tests' time rose 66% in a week, and four of the works that added the most had nothing before the merge to stop them (data: `research/new-tests-over-the-line-measured.md`).
- rejected: an agent proposed failing a new test on one reading over the limit; the owner rejected it, because a reading swings to 4 to 7 times the test's median, so 5.6 of 52 merges would be sent back on the swing alone, against 1.2 with three (data: `research/new-tests-over-the-line-measured.md`).

### decision a-named-page-test-runs-after-the-tests-before-it-in-its-file
A fast request runs each page test it names after the tests before it in its file, so that its time is the one it has in the full workflows; the tests run beside the request run alone.
- replaced: Running only the named page tests was on main; the architect changed it for the owner, because a test run first in its process read 219 to 358 ms against 72 ms in its place in its file (data: `research/page-test-position-measured.md`).
- rejected: an agent proposed running them only for the check's own runs again, by a new input of the fast workflow; the architect rejected it for the owner, because every project's fast workflow would need the input, and a test named alone would read 0.1 to 0.25 s over its time in the check.

### decision a-test-slow-on-mains-head-too-does-not-hold-a-work
A new test over the limit on a work's commit and, in three readings, on main's head too neither fails nor holds the work; one within the limit in any reading there still fails it.
- replaced: Holding the work where a new test was over the limit on main's head too was on main; the owner changed it, because a pull request merged outside the engine added tests of 250 to 535 ms, and the check then held the works that did not add them.
- rejected: an agent proposed taking every test main's head has as known, whatever it took there; the owner rejected it, because a test within the limit on main's head and over it on the work's commit is one the work made slow, which must still fail it.
- replaced: Judging a new test slow on main's head, and main red, by one reading there was on main; the architect changed it for the owner, because main went red on a test that reads about 100 ms in its place, one reading over the limit being enough there where the check before a merge needs three.

### decision a-pull-request-is-held-to-the-limit-of-a-new-test-by-its-full-run
A pull request's full run fails where a test its base's sources do not hold read over the declared limit there and in two runs again, each on a machine of its own.
- replaced: A pull request's run judging no single test's time was on main; the owner changed it, because a pull request merged outside the engine passed with tests over the limit, which the engine then took for every work's.
- replaced: Failing a pull request on that run's one reading was on main; the architect changed it for the owner, because a reading swings to 4 to 7 times a test's median, so the swing alone would fail a pull request (data: `research/new-tests-over-the-line-measured.md`).

### decision a-nightly-test-is-not-judged-by-the-limit-of-the-merge-check
This repository's full workflow lists the tests of the nightly groups in `rust-nightly-tests.txt` and `page-nightly-tests.txt`, and the check before a merge does not judge their time.
- rejected: an agent proposed judging every new test by the limit, a test of a nightly group too; the owner rejected it, because a slow new test could then not be put straight into the group: it would first have to be made faster, and the group could take only tests the merged checks have.

### decision a-pull-request-outside-the-engine-runs-the-full-workflow-once
A pull request not made by the engine runs the full workflow once, when opened as ready or made ready for review, and again each time it is made ready again; pushes run nothing.
- replaced: Running the full workflow on each push of a pull request outside the engine was on main; the owner changed it, because 83 of the 240 runs for 100 such merges were superseded or cancelled, which with 24 reruns is 14% to 18% of the 612 full runs counted.
- rejected: an agent proposed that the engine check and merge these branches in its own turn, running the full workflows once on the commit to merge; the owner rejected it, because it needs a new entry in the engine, and each merge would wait for a turn and a check of 5 to 10 minutes.

### decision hosted-checks-restore-builds-by-role
GitHub hosts the fast, full and nightly checks. Their jobs restore separate lint and test archives that pushes to main warm. A manual warm builds only its own ref.
- replaced: A local checkout per work was on main; the owner changed it, because concurrent checks queued on one machine and shared its disk, and the engine had to schedule and clean up the copies.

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

### decision the-checks-of-the-guards-are-the-code-of-a-crate-outside-the-test-paths
The guards' checks are non-test code of the crate `repo_rules`, a dev-dependency of the engine; its `tests.rs` files run them, and the engine's test gives the names check its vocabulary.
- replaced: The checks of the four guards as code in test files, under the test paths, was on main; the owner changed it, because a line that changes only tests could then change what judges the code, and the party checked could loosen its own check unseen.
- rejected: an agent proposed keeping the guard files (`silent`, `names`, `third_party`, `test_programs`) in the test paths; the owner rejected it, because a change to a guard's logic would then be found only by its own tests and the merge check.

### decision the-python-test-steps-run-only-in-the-full-workflow
Twelve `_test.py` files run as steps in ci.yml, only in the full workflow; `.config/nightly_groups_test.py` runs inside the carry test `the_groups_script_keeps_its_cases`.
- rejected: an agent proposed running these Python tests in the fast workflow too and naming them to `run_tests`; the owner rejected it, because the change touches the protected CI files and the test contract, and the fast workflow's extra time was not measured.

### decision the-whole-rebuild-of-each-commit-of-main-is-measured-each-night-under-the-gate
Each night this repository measures the whole rebuild at each commit main took since the last measured run, under the build machine's gate taken once, one build each, and reports its step seconds.
- rejected: an agent proposed measuring after each merge under the gate; the owner rejected it, because each merge would wait for the machine to empty, ten-odd to fifty-odd times a day, and would build from nothing or keep an 8 GB build directory, and need a report of its own for failed runs.
- rejected: an agent proposed only the `rust-build` measurement an agent asks for; the owner rejected it, because the merge that makes the whole rebuild grow must be named without anyone watching.
- rejected: an agent proposed measuring each commit twice under the gate and taking the smaller; the owner rejected it, because a unit that swings draws its own line from its own history, and twice would double the gate's hold (data: `research/whole-rebuild-per-merge-measured.md`).

### decision the-cold-build-is-measured-on-the-nuc
The `cold-build` measurement on the NUC compares processor time for building the tests or running Clippy.
- replaced: Timing cold builds on the former CI machine as well as the NUC was on main; the owner changed it, because GitHub now runs CI and the idle machine blocked installation when offline.
- rejected: an agent proposed measuring it on the build machine alone; the owner rejected it, because each try would hold the machine's other jobs 8 to 11 minutes, and the NUC's processor seconds, undisturbed by other jobs, would not be seen.

### decision tests-take-the-repositorys-deliver-flow-compiled-once-from-one-crate
The tests take the repository's deliver flow, the root flows derived from it and the files beside the flows, each read once for a process, from the crate `repo_flows`, whose tests check each.
- rejected: an agent proposed a cached helper in the tests of each crate that uses the flow, each deriving its own home; the owner rejected it, because the derivation and its guard test would stay in 5 to 8 copies that drift apart.

### decision a-tests-instructions-are-counted-by-a-declared-measurement-on-the-nuc
A test's instructions are counted in user space by the declared measurement `test-instructions` on the NUC, one piece for each named test, and not by a probe in the tested programs.
- rejected: an agent proposed counting them with a probe in the tested programs' allocator, run through `run_tests` on the 14900K; the owner rejected it, because the 14900K is a virtual machine that gives no counter, and the count belongs on the NUC, by a measurement the engine declares.

### decision the-pages-copy-of-the-engineer-flow-is-written-by-a-command
The page's copy of the engineer flow is written by `wf-agents flow definition`; the test that holds it to the route's answer names that command and, where they differ, gives only the lines to change.
- rejected: an agent proposed giving only the lines to change in the failure and adding no command; the architect rejected it for the owner, because the work would still read a failure text and change lines by hand, which the item meant to end.
- rejected: an agent proposed keeping no copy in the repository and having CI write it before the page tests; the architect rejected it for the owner, because it needs a change to the protected CI files and more compiling in the fast check, and the owner's page tests would need the file made first.
