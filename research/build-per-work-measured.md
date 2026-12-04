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

Since the runners' home was moved to Btrfs (4 December 2026), a new work's directory is a clone of main's whole build
(decision `a-work-has-a-checkout-and-a-build-of-its-own`). This section and the two after it are what was measured of
the copy that linked files and copied the kinds a build writes into, which the clone replaced: the lists, the checks of
main's linked files and the sizes below are of that copy, and the machine's disk, ext4 when they were measured, is
Btrfs now. What they found of how rustc and cargo use their files is why the owner took the file system to keep the
works apart rather than a list of kinds.

Measured by hand on 2026-12-01 on the same machine: each step's script of the workflows, run as a runner runs it, under
another account than the runners' (`bwrap` works under it; under the runners' it is not tried), with a local repository
in place of GitHub, on 22 of the 32 threads, the load average 10 to 28. Every step that builds or tests ran in the box
of `.github/work-build.sh`, where every work's directory stands at the same path. Times are processor seconds of the step
and all it ran (single-thread seconds); a request's are those `ci/fast_rust_tests.py` gives.

| What | Result |
|---|---|
| Main's directory for the tests, built from nothing (every test program, as the check before a merge builds them) | 540 s; 63 s of the clock. 3.0 GB of `target`: 1.1 GB the built crates, 2.0 GB rustc's incremental caches |
| Main's directory for the lint, built from nothing | 124 s |
| Main's directory brought up to date after a real merge (W614, 49 files, `decide` among them) | the tests 321 s, 44 s of the clock; the lint 50 s |
| The same after one line changed in `decide`, the lowest crate | 27.6 s, 23 s of the clock |
| The same after a merge that changed one test file of `carry` | 2.2 s |
| A new work's directory made from main's | 0 to 2 s; its own files 157 to 165 MB for the tests and 215 MB for the lint, against main's 5.4 GB, the rest linked (before the ThinLTO files were copied, as the next sections say) |
| A new work's first request, nothing changed, six tests in `carry::all` and `decide::all` | nothing compiled; 0.71 s in all. Before the box, the same request compiled 19 crates: 142.5 s |
| The same work's next request, one line of a test file of `carry` changed | `carry`'s test program compiled; 1.65 s |
| The next, one line of `decide`'s library changed | 16 crates compiled again; 6.8 s |
| A new work's first request whose commit changed one line of a test file of `carry` | that test program alone compiled; 1.45 s |
| The check before a merge, every test of the workspace, in a work's box after its fast requests | nothing compiled; 3,924 tests passed in 86 s of the clock |

Which files a copy links and which it copies (`copy_build` in the script): what a build writes into where it stands is
copied, that is rustc's list of a crate's sources (`*.d`), cargo's records (`.fingerprint`), the build scripts' outputs
(`build`), the locks of rustc's caches, the files of rustc's caches for the optimised crates' ThinLTO (`*.bc`,
`thin-lto-past-keys.bin`), the metadata of each crate rustc keeps in its caches (`metadata.rmeta`) and the checkout; the
libraries, programs and the rest of rustc's incremental caches are linked, as are `node_modules` and git's objects. A
first check, every file of main's directory hashed (SHA-256) before
and after a work made from it ran the three requests above, found nothing changed. It missed the ThinLTO files: that
work's requests changed no optimised crate in a way that rewrote them, or rewrote them as they were.

### A shared file written into where it stands

The ThinLTO files showed in the next case (2 December). Two works were made from main's directory before a merge of
W614; main's directory was then built again at the merge, and one work, caught up with it, built its tests: its test
programs did not link (`rust-lld: error: undefined hidden symbol: anon.…llvm.…`). Main's build had written into the
`*.pre-lto.bc` and `thin-lto-past-keys.bin` files of the incremental caches of `decide`, `flow`, `work`, `engine`,
`context` and one test program in place: 344 files of main's directory, linked into the works, had a time later than
the end of main's build before. So those are copied now, and the script stops a copy, and main's own next build, where a
file it links was written into after main's build ended (`written_into`), naming the files. That check, run as the next
copy began, is what found the 344.

Taking the write permission off every linked file, so that such a write fails at once, was tried first and does not
work: rustc refuses to build an output that exists and cannot be written, though it puts a new file in its place. A
work's first request then failed with `error: output file …/target/ci/deps/all-8d3455629e3a9a66 is not writeable --
check its permissions`, and, for the object files rustc keeps in its caches and links into a build again, with the same
error naming a `….rcgu.o`. Copying every linked file instead would cost each new work 1.1 GB of libraries and programs
and 0.44 GB of object files, against main's directory's 5.4 GB. git's objects are left out of the check: git sets the
time of an object it fetches again, which is no write into it, and its name is its content's hash.

With the ThinLTO files copied, a new work's own files take 249 to 334 MB, and making its directory took 1.0 to 1.3
processor seconds (5 to 31 s of the clock, the disk shared with other work).

### A shared file given a new time

The metadata rustc keeps of each crate showed in the next case (2 December). In a trial on the runners, a work's lint
after a line of `decide` changed passed, and the next new work's copy stopped: 28 `.rmeta` files of main's lint
directory were newer than the end of main's build. It was made again by hand on the same machine, with the script and
the jobs' steps as the section above runs them: main's directories built from nothing, a new work's taken, then one
request whose commit changed a comment of `decide`, a test file of `carry` and a file of the page, its steps run under
`strace -f`. Its lint ran clippy on `carry` and `decide`, which checked the 12 crates between them again.

1. rustc keeps each crate's metadata in its incremental cache (`metadata.rmeta`), and begins a new session of the cache
   by linking the files of the last one into it. Where the crate's metadata did not change, rustc puts a link to that
   file in the place of the crate's `.rmeta`: `linkat(".../incremental/work-…/s-…-working/metadata.rmeta",
   ".../deps/rmetaAxk7ME/full.rmeta")`, then `rename(".../deps/rmetaAxk7ME/full.rmeta", ".../deps/libwork-….rmeta")`,
   both by clippy-driver. In a work's directory the cache's file was main's, linked by the copy, so the work's `.rmeta`
   was main's file again.
2. After a check, cargo sets the time of the crate's `.rmeta` to the time the check of the crate began:
   `utimensat(…/deps/libwork-….rmeta, …)`, by cargo. That set the time of main's file. Nothing was written into it:
   the SHA-256 of every `.rmeta` of main's lint directory was the same before and after.

So 14 crates' metadata had a new time, 28 names in main's directory (the file in `deps` and its link in the cache), and
the next copy stopped. The tests' build of the same request linked main's metadata in the same way (16 crates) and set
no time on it: cargo does so only after a check. No other linked file was written into, or given a new time, mode or
owner, by the request's steps (clippy, rustfmt, eslint, tsc, the Rust tests named, Vitest) or by the clippy of the whole
workspace, the build of every test program and the page's build (Vite) as `ci.yml` runs them. The tests' own run, the
night's groups among them, was not traced.

So the copy copies the cache's `metadata.rmeta` as well: rustc then links the work's own file, and cargo sets the time
of the work's. With it, the same request changed no file of main's directories (the inode, size, time and mode of every
file, and the SHA-256 of every `.rmeta` of the lint's), and the next new work's copy went on; with the script as it was,
the same request gave the same 28 files a new time, and the copy stopped again. Of making a new work's directory, five
times for each role with the load at 2 to 9:

| | Before | After |
|---|---|---|
| The lint's own files | 215 MB | 249 MB |
| The tests' own files | 175 MB | 226 MB |
| Making the lint's, processor seconds | 0.52 to 0.55 | 0.55 to 0.69 |
| Making the tests', processor seconds | 0.57 to 0.59 | 0.61 to 0.68 |
| Making either, seconds of the clock (the disk shared with other work) | 0.7 to 16 | 1.1 to 9.3 |

### A work that catches up with main

A work's directory is made from main's build once. When main has merged other works since and the work is moved onto
them (a rebase, or any catching up), its directory compiles again all that main changed, which main's directory holds
built. Measured on 2 December, in processor seconds: six tests named as above, and the build of the check before a merge
(`cargo nextest run --workspace --no-run`) after them.

| Case | Without remaking the directory | Remade from main's at `take` |
|---|---|---|
| Main merged W614 (49 files, `decide` among them); the work had changed one test file of `carry` | the request 113.0, the merge check's build 168.4 (14 crates more): 281 | making 1.3, the request 1.35, the merge check's build 0.3 (nothing compiled): 3 |
| Main changed one test file of `carry`; the work had changed one line of `decide` | the request 1.3, the merge check's build 18.0: 19.3 | making 1.2, the request 5.7, the merge check's build 19.6: 26.5 |

The script remakes the directory where main's head is not the commit it was made from and the commit it is moved to
holds main's head. That costs a work whose own change is low and main's small change about 7 seconds, and saves a
work that main moved past with a low change about 280. A cheaper rule would choose by the crates each side changed:
remake only where what main changed since the directory was made reaches more crates than the work's own change does.
In both cases above that rule chooses the cheaper way; it is not built.


## The fast workflow's requests, before and after the commands

Measured on 2 December, each step's shell run by hand as a runner runs it, in processor seconds. Before: main's
`fast.yml`, in runner checkouts another work had left (a copy, before each request, of checkouts in which it had run a
commit before W614). After: `fast.yml` with `ci/fast_rust_tests.py`, `ci/fast_lint.py` and
`ci/fast_page_tests.py`, in a work's directory made from main's. Each request ran its tests job and then its lint job.
GitHub's own work (the runner, `actions/checkout`, `actions/upload-artifact`) is not in these numbers.

| Request | Before: tests, lint | After: tests, lint |
|---|---|---|
| 1. A test file of `carry` changed, four of its tests named | 334.5, 90.0 | 5.9, 2.9 |
| 2. A file of the page changed, one page unit test named | 53.4, 90.6 | 1.0, 9.2 |
| 3. Nothing changed since request 2, the four tests of request 1 named | 349.1, 94.1 | 0.5, 0.2 |
| 4. A line of `decide` changed, a test of `decide` and one of `carry` named | 350.8, 96.7 | 5.7, 6.3 |

Before, the tests job built every test program of the workspace (310 to 326 s, most of it what the other work's commit
left different) and listed every page test with Vitest (23 s), and the lint job built the page (27 to 32 s), type
checked and linted the whole page (14 s) and ran clippy on the whole workspace (45 to 47 s). After, the largest pieces
are the compiling of what the request's change reaches and, where the page changed, its type check (8.2 s, the whole
page from no record). Main's lint build keeping the fast lint's records of the page, tried, brought that type check to
6.6 s at a cost of 24 s to every build of main's, and is not kept.
