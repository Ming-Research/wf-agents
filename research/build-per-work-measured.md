# What a build kept for each work saves, and what a new one can start from

Whom it serves: decision `a-work-has-a-checkout-and-a-build-of-its-own`, whose reasons it records, the script
`.github/work-build.sh` and the workflow `work-builds.yml`, whose way of making a new work's directory rests on it, and
whoever next changes where the tests compile. It is kept until that changes.

Each claim says how it is known: (read) from GitHub's records of runs of main's workflows, (measured) in the runs named,
started by hand on 2026-12-01 on the owner's machine. The machine was busy in every measured run, as it is on a working
day: its load is said at the end.

## What was lost with a build for each runner

1. The eight runners kept a checkout and a target each, and works landed on them at random. The numbers the choice was
   made on (read by the assistant, 133 fast runs in 2 hours 20 minutes of 2026-12-01): a run of the Rust tests whose
   runner had last built another work compiled a median of 44 s (110 runs, a median of 16 crates built), and one whose
   runner had last built the same work 11 s (8 runs); the tests themselves ran a median of 0.2 s. Of 130 test jobs, 51
   overlapped another of their own work.
2. The same read again for this change, over the test jobs of the fast runs of 00:30 to 04:40 UTC that day, the work
   taken from the `Work:` line of the commit tested: 141 whose runner had last run another work compiled a median of
   49 s (mean 47 s, a median of 16 crates), and 11 of the same work a mean of 10 s (median 1 s). 24 works had runs in
   those four hours.
3. The full workflow ran the Rust tests in three jobs. In six checks (read by the assistant) the three compiled 133 s
   together on average, and the longest of them 67 s. Over the 26 checks that ran all three from 2026-11-30 18:14 to
   2026-12-01 04:36 UTC, read again for this change, it was 121 s and 56 s.

## What a new work's directory can start from

Measured on the machine, with cargo and rustc 1.99.1.

| Question | What was found | How known |
|---|---|---|
| Is a crate of this project, built at one path and copied with its sources and times to another, right there? | No. cargo says `Fresh`, and the test's `CARGO_MANIFEST_DIR` is the first path: it reads the files of the other checkout. | measured, run 46580137647, on a package of one file |
| Is rustc's incremental cache of use at another path? | No: `completely ignoring cache because of differing commandline arguments`, the arguments being the same and the directory another. | measured, run 46580137647, `-Zincremental-info` |
| Can a work see its directory at a path that is the same for every work? | Not by `unshare`: the machine refuses it a user namespace (`unshare: write failed /proc/self/uid_map`). Bubblewrap (`bwrap --bind`) does make one, which the machine's AppArmor allows it; the last section uses it. | measured, run 46577933816; bubblewrap measured by hand, as the last section says |
| What of a target is the crates of other projects? | 0.6 GiB of 46.5 GiB of one runner's target of the tests, 0.3 of 4.8 of its lint's (`cargo clean --workspace --dry-run`). Of a target built from nothing: 426 MB of 6.4 GB, and 184 MB of 1 GB. | measured, runs 46580137647 and 46580588890 |
| How long does copying those and `node_modules` (464 MB, 24,000 files) take? | Copied: 1 s for the lint, and 49, 123 and, waiting for main's build included, 427 s for the tests, while the disk was taking all it can. Linked: 1 s. | measured, runs 46581225030, 46581197175, 46580584917 and 46582069587 |
| How long does `npm ci` take? | 4 s and 39 s, of two at once. | measured, run 46580588890 |

So a new work's directory held links to main's build of the crates of other projects and to its `node_modules`, and
every crate of this project was compiled once in it. The last section replaces that with a copy of main's whole build,
seen at one path in a box.

Whether a link is written into was tried (measured, run 46583164117): cargo's records of five of those crates were
removed in a work's directory, so that cargo compiled them again there. The compiler put a new file in the place of each
link (the work's `libserde_core` had an inode of its own after, and main's kept its own, linked by nothing), and main's
libraries, records and build scripts had the same SHA-256 before and after it was done once more.

## What a run compiles with a build of the work's own

The compile time is the one cargo says (`Finished ... in`), of every test binary of the workspace; each run then ran one
test.

| Run | Compiled | Time |
|---|---|---|
| Main's first, from nothing | everything, the crates of other projects too | 131 s (run 46580588890) |
| A work's first, from main's | the 17 crates of this project | 59, 87 and 94 s (runs 46582069587, 46580584917, 46581225030) |
| The same, a pull request's full run | the same | 98 s, then 208 s for its 3,816 tests, those of the night's groups among them (run 46581197175) |
| The pull request's next full run, with a test of `crates/carry` changed | 1 crate | 39 s, then 107 s for the tests (run 46583163529) |
| A change of one line of `crates/carry` | 2 crates | 32 s (run 46582061830) |
| A change of one line of `crates/decide` besides, asked for at the same time | 16 crates | 68 s, after a wait of 49 s for the run before it to give the directory back (run 46582065471) |
| A commit of this change, with changes in `crates/flow` and `crates/carry` | 16 crates | 40 s (run 46583159750) |
| Clippy, from nothing; a work's first, from main's; a pull request's first | everything; then the 17 crates | 50, 13 and 17 s (runs 46580588890, 46581225030, 46581197175) |

A crate at the bottom, such as `decide`, makes cargo compile most of the others again whatever is kept. What a build of
the work's own takes away is compiling again what another work changed, and compiling one thing twice, on two runners,
for two runs of one work.

## The machine

32 threads, 123 GB of memory, 97 to 106 GB of it the page cache; the runners' home is on a SATA disk (Samsung 860 EVO,
ext4, 915 GB, 503 to 560 GB used during the runs), which was written to at 180 to 258 MB/s in most looks. The load
average was 40 to 82, the share of the last minute in which something waited for a processor 10 to 66 %
(`/proc/pressure/cpu`), and 5 to 8 jobs ran. A build of the tests from nothing writes 6 GB. A work's directory for the
tests is 6.3 GB after its first run and 8.0 GB after two changes (of which the incremental cache is 2.9 and 4.6 GB), and
for the lint 1 GB. Removing three of them, 25 GB, took 161 s (run 46583895863).

## A new work's directory as a copy of main's whole build, in a box

Measured by hand on 2026-12-01 on the same machine: each step's script of the workflows, run as a runner runs it, under
another account than the runners' (`bwrap` works under it; under the runners' it is not tried), with a local repository
in place of GitHub, on 22 of the 32 threads, the load average 10 to 28. Every step that builds or tests ran in the box
of `.github/work-build.sh`, where every work's directory stands at the same path. Times are processor seconds of the step
and all it ran (single-thread seconds); a request's are those `docs/fast_rust_tests.py` gives.

| What | Result |
|---|---|
| Main's directory for the tests, built from nothing (every test program, as the check before a merge builds them) | 540 s; 63 s of the clock. 3.0 GB of `target`: 1.1 GB the built crates, 2.0 GB rustc's incremental caches |
| Main's directory for the lint, built from nothing | 124 s |
| Main's directory brought up to date after a real merge (W614, 49 files, `decide` among them) | the tests 321 s, 44 s of the clock; the lint 50 s |
| The same after one line changed in `decide`, the lowest crate | 27.6 s, 23 s of the clock |
| The same after a merge that changed one test file of `carry` | 2.2 s |
| A new work's directory made from main's | 0 to 2 s; its own files 157 to 165 MB for the tests and 215 MB for the lint, against main's 5.4 GB, the rest linked |
| A new work's first request, nothing changed, six tests in `carry::all` and `decide::all` | nothing compiled; 0.71 s in all. Before the box, the same request compiled 19 crates: 142.5 s |
| The same work's next request, one line of a test file of `carry` changed | `carry`'s test program compiled; 1.65 s |
| The next, one line of `decide`'s library changed | 16 crates compiled again; 6.8 s |
| A new work's first request whose commit changed one line of a test file of `carry` | that test program alone compiled; 1.45 s |
| The check before a merge, every test of the workspace, in a work's box after its fast requests | nothing compiled; 3,924 tests passed in 86 s of the clock |

Which files a copy links and which it copies (`copy_build` in the script): what a build writes into where it stands is
copied, that is rustc's list of a crate's sources (`*.d`), cargo's records (`.fingerprint`), the build scripts' outputs
(`build`), the locks of rustc's caches and the checkout; the libraries, programs and incremental caches rustc and the
linker make are linked, as is `node_modules`. That rustc and the linker put a new file in the place of those rather than
write into them was not read from their sources; the check below is what holds it. Every file of main's directory for the tests (42,696, `.git` and `node_modules` with them) had the same SHA-256 before a work
made from it ran the three requests above, the last of which compiled 16 crates again, and after; and every file of that
work's directory was the same before and after main's directory was brought up to date with a change of `decide`.

