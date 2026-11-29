# Testing wf-agents

How wf-agents itself is tested: its own CI workflows, the machines they run on and how they stay within their time.

### decision wf-agents-ci-runs-on-the-owners-machine
Jobs that build or test on Linux run on the owner's `14900k` runners, the job that builds the macOS program on GitHub's macOS arm64 machine, and jobs that build nothing on GitHub's.
- replaced: Every job that builds, the macOS program's included, running on the owner's machine was on main; the owner changed it, because that machine is Linux and the program is for macOS on arm64.
- rejected: an agent proposed building the macOS program on the 14900k by cross-compiling; the owner rejected it, because it needs Apple's SDK and a C cross compiler for the bundled SQLite, a setup nobody has tried, and a signed program that starts on a Mac.
- replaced: One job that built nothing off the owner's machine, the job that sums the run up, was on main; the owner changed it, because the job that says what changed and the job that checks the tree build nothing and need none of the eight runners.
- replaced: The fast CI on GitHub's hosted runners was on main; the owner changed it, because a runner on his build machine changes nothing in the engine, keeps one definition of how tests run, and stays separate from his laptop.
- replaced: The full CI on GitHub's runners was on main; the owner changed it, because his machine runs it faster, as the old system came to do.
- rejected: an agent proposed checking several works together in one run of the full CI; the owner rejected it, because he chose to move the full CI to his machine instead, which is faster.
- rejected: an agent proposed not using the machine's runners until the owner narrowed them to this repository in GitHub's settings; the owner rejected it, because a pull request from outside runs only with his approval.

### decision wf-agents-ci-runs-only-where-someone-reads-it
wf-agents' full workflow runs when the engine asks for it by hand and on each pull request into main that is neither a work's nor a fork's; no push to main and no work's pull request starts it.
- replaced: Running the full workflow on every pull request into main and on every push to main was on main; the owner changed it, because nothing reads a push, nor the run of a work's pull request, which repeats the run the engine asks for (data: `research/ci-unread-runs.md`).
- rejected: an agent proposed running it only when the engine asks, with no pull request trigger at all; the owner rejected it, because the owner reads the run of a pull request opened in a session before it merges (data: `research/ci-unread-runs.md`).

### decision wf-agents-ci-runs-only-the-trees-check-for-a-change-of-only-the-tree
The full workflow runs only `scope`, `tree` and `check` where every changed file, and the old path of each rename, is under `design/`; where `scope` cannot tell, it runs every job.
- replaced: Every job on every change, the tree's checks among the lint job's steps, was on main; the owner changed it, because 21 of 247 merges of a stretch of main changed only the tree and no test reads its files (data: `research/ci-job-split-measured.md`).
- rejected: an agent proposed no job at the start, each job of the code deciding for itself in its first steps; the owner rejected it, because each would take a runner and carry its own copy of the rule.

### decision wf-agents-ci-keeps-the-pages-tests-in-a-job-of-their-own
The full workflow runs the page's type-check, lint and build in the job `page` and its tests in the job `page tests`.
- replaced: The page in one job was on main; the owner changed it, because the page job took 99 to 149 s and was the longest job in 9 of 16 runs of main (data: `research/ci-job-split-measured.md`).

### decision wf-agents-ci-bounds-each-test-and-job
wf-agents' workflows stop and fail a test still running at the line the engine gives them from the history of the tests' times, and a job past its limit, which is 15 minutes for the Rust tests.
- replaced: A 30-minute limit on a job, and no limit on a single test, was on main; the owner changed it, because the flow's gates limited only single tests, and nothing limited the whole run.
- replaced: A stop of 60 seconds for a test, and of 300 seconds for the walks of random histories, was on main; the owner changed it, because a test that runs too long is judged by its own history, not by a number written in.
- rejected: an agent proposed no stop for a single test, the job's limit its only bound; the owner rejected it, because a test that hung would hold its job for up to 15 minutes and the job is cancelled with no JUnit, so the test is found only from the log.

### decision wf-agents-tests-build-dependencies-optimized
wf-agents' CI builds its tests with the dependencies and the crates context, engine, decide and work fully optimized, its other own crates unoptimized, and the flow crate at level 1.
- replaced: Test builds unoptimized throughout, with SQLite built for debugging, was on main; the owner changed it, because slow CI was the first thing to fix, or the iterations would never end.
- replaced: Building the workspace's own crates at level 1 was on main; the owner changed it, because the build, not the tests, was the larger part of each run.
- replaced: Building context, engine, decide and work unoptimized with the other own crates was on main; the owner changed it, because the situations test ran 330 s unoptimized against 63 s at level 3, which costs 5 s more to compile (data: research/situations-search-measured.md).

### decision wf-agents-ci-splits-its-tests-by-count
wf-agents' CI runs its Rust tests in three jobs, each running a third of every binary's tests by nextest's count, not by any list kept by hand.
- replaced: One machine running the groups of tests one after another was on main; the owner changed it, because CI took about 23 minutes, and slow CI makes the iterations endless.
- rejected: an agent proposed four jobs, each first running its share of a hand-kept list of the long tests; the owner rejected it, because it was about ten seconds faster on two runs, and the list goes stale as the tests change.
- rejected: an agent proposed dividing the Rust jobs by the time of their tests; the owner rejected it, because the longest test alone took 101 s in a run, and a job that holds it cannot take less (data: `research/ci-job-split-measured.md`).

### decision wf-agents-tests-compare-by-the-first-difference
wf-agents' tests compare with the `assert_eq!` and `assert_ne!` of the crate `test_support`, which say where two values first differ within a bound; clippy forbids the standard library's.
- replaced: Comparing with the standard library's `assert_eq!` and `assert_ne!`, which print both sides whole, was on main; the owner changed it, because a test that compared two nearly equal states printed 1.74 million bytes, and the one place that differed was lost in them.

### decision wf-agents-histories-say-each-place-once
A failing test of random histories says a line for each place a property broke, then the message of the history with the fewest steps once and the end of its steps, in at most 4,000 bytes.
- replaced: Each failed seed's whole message, said again with every step of the first failed seed, was on main; the owner changed it, because one test printed 1.74 million bytes, the same text twice, and the round that read it grew too long and the work stopped for him.
