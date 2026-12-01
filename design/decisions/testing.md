# Testing

How this repository's own tests are divided into those run before every merge and those run every night.

### decision nightly-tests-are-groups-run-before-a-merge-only-where-it-touches-them
The tests of the groups in `.config/nightly.toml` run every night on main and before a merge only where the change touches what the group reads; every other test runs before every merge.
- replaced: Running every test before every merge was on main; the owner changed it, because the tests' time grew too fast with nothing before the merge to stop a slow test being added, and a test that is slow and needed all the same can run at night.
- rejected: an agent proposed marking each test itself (`#[ignore]`, a vitest tag) with a second table from group to paths; the owner rejected it, because nextest's filtersets cannot see why a test is ignored, so the table must be kept in step, and an ignored test does not run when asked for by name.
