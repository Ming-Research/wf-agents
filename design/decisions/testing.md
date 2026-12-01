# Testing

How this repository's own tests are divided into those run before every merge and those run every night, and what a fast run of some of them does.

### decision nightly-tests-are-groups-run-before-a-merge-only-where-it-touches-them
The tests of the groups in `.config/nightly.toml` run every night on main and before a merge only where the change touches what the group reads; every other test runs before every merge.
- replaced: Running every test before every merge was on main; the owner changed it, because the tests' time grew too fast with nothing before the merge to stop a slow test being added, and a test that is slow and needed all the same can run at night.
- rejected: an agent proposed marking each test itself (`#[ignore]`, a vitest tag) with a second table from group to paths; the owner rejected it, because nextest's filtersets cannot see why a test is ignored, so the table must be kept in step, and an ignored test is not run when named.

### decision a-fast-run-does-only-what-its-request-needs
A fast run is the project's command `ci/fast`, which builds and runs only the programs that hold the tests named and lints only what is not as it last passed.
- replaced: A fast workflow that built every test program and the page, listed every page test, and linted everything anew was on main; the owner changed it, because a request is to take about five seconds, by doing less work and not by compiling in more threads.

### decision a-test-that-needs-no-page-is-built-without-it
A build given `WF_BUILD_PAGE=none` carries no page and the program says so; a release build refuses it, and a fast run gives it unless a program it runs is named `real_page…`.
- replaced: Every build of the program carrying the page, and failing without its build, was on main; the owner changed it, because the page is no part of compiling what does not need it, and its build takes 20 s.
