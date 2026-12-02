# Testing

Where this repository's own tests are built, and how they are divided into those run before every merge and those run every night.

### decision nightly-tests-are-groups-run-before-a-merge-only-where-it-touches-them
The tests of the groups in `.config/nightly.toml` run every night on main and before a merge only where the change touches what the group reads; every other test runs before every merge.
- replaced: Running every test before every merge was on main; the owner changed it, because the tests' time grew too fast with nothing before the merge to stop a slow test being added, and a test that is slow and needed all the same can run at night.
- rejected: an agent proposed marking each test itself (`#[ignore]`, a vitest tag) with a second table from group to paths; the owner rejected it, because nextest's filtersets cannot see why a test is ignored, so the table must be kept in step, and an ignored test is not run when named.

### decision a-work-has-a-checkout-and-a-build-of-its-own
The jobs that compile use, on the owner's machine, a checkout and a build of the work's own, removed once it merges or no job takes them for a day, and one job runs all the Rust tests.
- replaced: A checkout and a build of each runner's was on main; the owner changed it, because works land on runners at random, and a run on a runner that last built another work compiled a median of 44 s, against 11 s for the same work (data: `research/build-per-work-measured.md`).
- replaced: The Rust tests split over three jobs was on main; the owner changed it, because all three run on the one machine and each compiles every test binary, 133 s together against 67 s for the longest (data: `research/build-per-work-measured.md`).
- rejected: an agent proposed that the three jobs share one compile; the owner rejected it, because it is a stopgap beside a build of each work's own.
