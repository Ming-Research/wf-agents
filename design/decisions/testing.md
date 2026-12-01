# Testing

How this repository's own tests are divided into those run before every merge and those run every night.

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
