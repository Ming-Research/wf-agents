# Fast checks of a Rust project

How a Rust project is arranged and built so that a change is checked in seconds. The principles are written for any
Rust project. Each one is a hypothesis until the last section says a measurement holds it. When a measurement speaks
against a principle, this document is changed first and the code after it.

## What is asked

A fast check answers one request: a commit, and the names of some tests. The answer says whether each named test
passes. An agent asks after every small change, so one piece of work asks many times, and the answer must come in
seconds wherever in the project the change is.

A change of one crate can break the crates that use that crate. So the project is also judged by a second number:
what it costs to bring everything up to date after a one-line change of its lowest crate. This document calls that
number the whole rebuild.

## How time is counted

1. Every time is single-thread seconds: the processor time one core needs. A machine runs many requests at once, so
   time bought with more threads is not saved.
2. A time is given for one request and taken apart: each piece, its seconds, and whether the request needed the
   piece. The pieces add up to the whole.
3. Waiting for a free machine is not counted.
4. A claim about speed rests on a measurement: one thing is changed, the same request runs before and after, on one
   core of an idle machine.
5. Processor seconds are not the whole cost of a request that writes. A build writes what it compiled, and a disk
   writes only so many bytes a second. So a request is also counted by the bytes it writes, and what a machine carries
   is measured with as many requests at once as it is meant to carry, on the disk the builds are kept on: requests
   answered a minute, and how busy the processor and the disk are.

## Where the time goes

After a change, a build does three things, and a request needs nothing else:

1. It compiles again each crate the change reaches.
2. It compiles again each test program the change reaches.
3. It links each of those test programs.

Cargo's own work and the tests' own time come on top. A test program is one executable file that holds many tests.

Four facts of Rust and Cargo decide the cost:

- The crate is the unit. When rustc compiles a crate again it reads the crate from its first line. The cache rustc
  keeps for the crate saves the later steps, not the reading.
- Cargo compiles again every crate that uses a changed crate, whatever was changed, a private function too. No
  setting skips a crate whose dependency kept its public interface. So a change costs in proportion to the lines of
  code above it.
- Where a change alters what the crates above use, rustc does more than read them: it checks them and generates
  their code again. That costs several times the reading, and most of all in a crate that is built with
  optimisation.
- A crate whose tests are written in its source files is compiled twice: once as a library and once more with its
  tests.
- Each test program is linked whole, with every library the test program uses. Each file directly under a crate's
  `tests/` directory becomes a test program of its own.
- Cargo turns the compiler's cache inside a crate off where the environment variable `CI` is set. A check that
  runs with `CI` set must set `CARGO_INCREMENTAL=1`, or every crate the change reaches is compiled from nothing.

## The principles

1. **A request does only what the request needs.** It builds the test programs that hold the named tests and what
   those programs depend on. It builds or lists nothing of another part of the project, such as a web page, unless a
   named test needs that part. The lint of a request looks only at what differs from a commit whose whole lint
   passed: a finding in a file the change did not touch was there at that commit too. What a change can break in a
   file it did not touch is left to the check before the merge, where the record of past requests shows that to be
   rare.
2. **Each piece of work has its own build directory.** The directory is kept between the requests of the work and
   begins as a copy of the finished build of the main branch. A request then compiles only what the work changed.
   What rustc and Cargo keep of a build is good only at the path it was made at, so every directory is seen at one
   path while a build runs in it; a copy made at another path is compiled again whole.
3. **Third-party crates are compiled once.** Their features are the same whichever part of the project is built, so
   no request compiles a third-party crate again. Cargo chooses a third-party crate's features from the crates being
   built, so a build of one crate alone asks for other features than a build of the whole workspace, and compiles the
   third-party crates and every crate above them a second time. One crate of the workspace therefore names every
   third-party crate with all the features the workspace uses, every other crate depends on that one for its tests,
   and a check holds the list. The dependency is for tests only, so that a feature only tests use does not reach the
   program the project ships.
4. **A crate has one test program.** Each file under the crate's `tests/` directory is a module of that one program,
   not a program of its own; tests that start the project's built binary are modules of it too. A check counts the
   test programs of each crate. A crate with tests in its source files has a second program, the one Cargo builds
   from the library together with those tests.
5. **A library that holds no test builds no test program.** Its manifest says so. (An earlier form of this principle
   asked for more: every test moved out of the source files, so that a crate's code is compiled once. A trial spoke
   against it; the last section says why.)
6. **The fast check uses the build settings that cost the fewest seconds.** It carries no debug information, no symbol
   names and no optimisation, except where a measurement shows that the named tests need one of them. The check before a merge
   uses the same settings, so that it builds on what the fast checks of the work left.
7. **No crate costs more for each line than the others without a known reason.** The table of the method below shows
   such a crate; the reason is found and removed, or written down.
8. **Nothing is built, loaded or started in order to find a test.** The command finds the test program of a named
   test by reading the sources: the modules in the test's name lead to the file that holds it. A test of another
   kind, such as a test of the web page, is found in the same way, by reading the test files for its name.
9. **The numbers are held by measuring.** Before each merge the project measures the whole rebuild and a few recorded
   requests, and compares each with its own history. A merge that makes one of them grow is named, with the piece that
   grew.
10. **A test earns its seconds.** A test waits for no real time: where the code under test waits, the test moves a
    clock it holds, or a stand-in it ticks. A test that searches, by random histories or by every path within a bound,
    is kept only where its record shows that it caught defects no direct test held; otherwise direct tests of the
    cases it was written for take its place. A test that still takes long says why. This is what lets principle 6
    drop optimisation: the tests that need optimised code to finish are the ones that search.

## What no check can hold

What many crates use should change seldom, because a change there reaches everything above. No tool can see that a
piece of code will change often, so this is not a principle. The measure of principle 9 shows when it slips.

## The bounds that remain

- The whole rebuild cannot fall below the reading of every line above the change, plus the links. Only less code
  above the change lowers this bound. Test code is usually the larger part of it.
- Many requests at once cannot be answered faster than the disk writes what they compile. Where the disk is the
  limit, the processor stands idle, and fewer processor seconds a request change nothing. The bound is moved by the
  storage the build directories are kept on and by how the filesystem writes, not by the project.
- Another language does not remove the bound by itself. Go was measured the same way: it also compiles again every
  package above a change, and it keeps no cache inside a package.

## The method

1. Take one real request of a finished piece of work. Run each piece of the check once, on one core, and write down
   each piece's seconds.
2. For each crate, add one unused private function, build again everything that became stale, on one core, and write
   down which crates and test programs were built and their seconds. The script `ci/whole_rebuild.py` does this
   for any Rust workspace and names nothing of this project.
3. Take the largest piece. Apply the principle that speaks of it. Measure again in the same way.
4. Where the result speaks against a principle, change this document first.

## What is measured

wf-agents, 1 December 2026: 17 crates, about 102,000 lines of program and 167,000 lines of tests, 62 test programs.

| Measured | Single-thread seconds |
|---|---|
| A crate compiled again where nothing it uses changed | about 0.03 for each 1,000 lines |
| All 17 libraries compiled again | 5.9 |
| All 62 test programs compiled again and linked | 17.3 |
| One test program linked | 0.02 to 0.41 |
| Cargo's own work in one build | 0.1 to 0.4 |
| The whole rebuild after one private function added to the lowest crate | 24.3: libraries 6.1, test code 10.9, links 6.9, Cargo 0.4 |
| The same, measured again in another directory | 23.7: libraries 5.8, test code 10.8, links 6.7, Cargo 0.4 |
| The same without debug information | 19.9: libraries 5.5, test code 10.4, links 3.7, Cargo 0.4 |
| The whole rebuild after a real merge (282 lines of the lowest crate changed, and six crates above it), without debug information | 162: libraries 59, test code 100, links 4 |
| The same with no crate of the workspace optimised | 69: libraries 25, test code 39, links 5 |
| One library of 8,000 lines compiled from nothing at optimisation level 1 | 32, of which the optimiser 23 |
| One library of 13,000 lines compiled from nothing with no optimisation | 2.8 |
| The 41 heaviest tests, run one after another: built optimised, and built with no optimisation | 408, and 2,256 |
| After the tests that searched were replaced: all 3,936 tests run one at a time, with five crates optimised, and with none | 97.2, and 102.9 |
| The whole rebuild after each of three real merges that changed the lowest crates: with five crates optimised, and with none | 164, 174 and 221; and 89, 70 and 100 |
| With principles 3 and 4 carried out and no debug information: the whole rebuild after one private function added to the lowest crate | 16.9 |
| The same change, building only the lowest crate's own tests | 0.6 |
| The same change, building only the tests of the largest crate, which stands above ten others | 3.9 to 4.6 |
| One real request (a test file of the largest crate changed, four tests named), in the work's own directory | 5.6: compiling 3.7, links 0.8, the tests 0.45, Cargo 0.5, listing the tests 0.2 |
| 2 December 2026, with no crate optimised: the whole rebuild after one private function added to the lowest crate | 18.0: tests in the sources 5.7, libraries 4.8, 26 links 3.6, test programs under `tests/` 3.1, the binary and Cargo 0.8 |
| The same day, through GitHub on the project's own runners, each request's tests and lint: a new work, a test file of the largest crate changed, four tests named | 2.8 and 2.1 |
| The same request sent again, nothing changed | 0.4 and 0.1 |
| A file of the page changed, one test of the page named | 1.9 and 6.2, of which the page's types 5.5, checked for the first time in that directory |
| A line of the lowest crate changed, one test there and one in the largest crate named | 5.5 and 1.0 |
| Making a new work's directory from main's: processor seconds, and the work's own files | 0.6 to 0.7; 226 MB for the tests and 249 MB for the lint |

What the machine carries, measured on the build machine without GitHub: loops that each send one request after
another (a test file of the largest crate, a line of the lowest crate, a file of the page, by turns, the lint with
every second request), for three minutes. The build directories were on an ext4 filesystem on a SATA disk that wrote
61 to 79 MB a second.

| Loops at once | Requests answered a minute | Clock of a request, median | Processor seconds a request, median | Threads busy | Disk busy |
|---|---|---|---|---|---|
| 1 | 7.7 | 8.0 | 6.3 | 3% | 83% |
| 4 | 13.1 | 13.9 | 6.7 | 5% | 94% |
| 8 | 16.2 | 29.0 | 5.6 | 6% | 92% |
| 16 | 13.8 | 49.2 | 6.8 | 5% | 92% |
| 8, the build directories on memory | 98.6 | 4.6 | 8.1 | 52% | 1% |
| 8, the two writes the filesystem makes at once avoided | 80.3 | 5.9 | 7.7 | 36% | 96% |
| 8, the compiler's cache inside a crate off | 27.2 | 19.0 | 36.8 | 51% | 82% |

One request after a line of the lowest crate changed wrote 705 MB, 445 MB of it the compiler's caches inside the
crates. Its test step took 6.8 seconds by the clock for 5.3 of the processor, and 2.9 with the directory on memory.
The waiting was in two kinds of call, which ext4 answers by writing the file out at once: a rename of a new file over
an old one, as rustc does with each crate's cache, and a file cut to nothing and written again, as Cargo does. On that
disk a rename over an 8 MB file took 119 ms at the median, and 0.18 ms where the old file was removed first.

The whole rebuild after one private function added to each crate, before the principles were carried out and after
(17 crates then; 19 now, with `third-party` and `page`), on an idle machine:

| Crate changed | Crates that use it | Before | After |
|---|---|---|---|
| The lowest, `decide` | 15 | 24.3 | 16.9 |
| `flow` | 11 | 22.0 | 15.2 |
| `work` | 9 | 19.9 | 13.9 |
| `engine` | 7 | 18.7 | 13.3 |
| `store` | 6 | 16.8 | 12.1 |
| `driver` | 4 | 15.2 | 11.4 |
| `test_support`, which every crate's tests use | 16 | 19.2 | 11.3 |
| `service` | 3 | 12.5 | 9.9 |
| `context` | 3 | 12.7 | 9.3 |
| `carry`, the largest | 1 | 7.4 | 5.2 |
| `web` | 1 | 6.9 | 5.4 |
| The binary, `wf-agents` | 0 | 1.7 | 1.4 |

After: for the lowest crate, libraries 4.8, the binary 0.5, test code 8.6, links 2.8, Cargo 0.3.

What each principle rests on today:

| Principle | State |
|---|---|
| 1 | Measured in part: the request above compiled two test programs where the present check, on a directory another work left, compiled twelve crates. With principle 3 carried out, a build of only the tests named costs 0.6 to 4.6 seconds after a change of the lowest crate, where a build of everything costs 16.9. The command is written for Rust tests (`ci/fast_rust_tests.py`, with a test of its own): a request that changed one test of the largest crate and named four cost 4.2 to 4.6 seconds, 3.6 to 4.0 of them compiling that crate's 63,000 lines of code and tests; a request after a change of the lowest crate, naming one test there and one in the largest crate, 4.7 to 4.8; a request with nothing changed 0.3. The lint is a command of its own (`ci/fast_lint.py`): it checks the files and crates the change touched, clippy only the crates changed since their lint last passed in the work's directory, and the page's types as two projects, its sources and its tests. Through GitHub on the project's own runners, a request's tests and lint cost 0.5 to 8.1 seconds together (the table above); the workflows call both commands. |
| 2 | Measured, on the project's own runners too: in the work's own directory only what the work changed was compiled, and a new work's first request compiled only that. A copy by hard links holds only for files a build replaces and never touches where they stand. Two kinds were found that it does touch, and are copied: the files rustc keeps for an optimised crate's link-time optimisation, which it writes where they stand; and the metadata rustc keeps of a crate in its cache, which it links into the place of the crate's `.rmeta` where the metadata did not change, and whose time Cargo sets after a check build such as clippy's. Linked, that file was main's, and a work's lint gave main's files a new time. A check before each copy names any file of main's build that changed after the build ended. |
| 3 | Measured both ways. A build of the whole workspace compiled no third-party crate again. A build of one crate's test program alone, in a directory where everything was built, compiled 30 crates again, third-party ones among them, in 87 seconds; and one crate's tests did not compile alone, because a feature the tests need was only switched on by another crate. With the crate that names every feature, and a test of the workspace that holds its list, every build of one crate's tests or of one test program compiled nothing after a build of the whole workspace. As a dependency of the crates' code that crate put a feature of tests into the shipped program; as a dependency of their tests only, the shipped program is the same as before, byte for byte in size, and every test build still compiles nothing again. |
| 4 | Carried out and measured: 47 test programs under `tests/` became 13, every test kept, and a test of the workspace fails where a crate has a second one. Of the whole rebuild, the links fell from 3.7 to 2.7 and the test code from 10.4 to 9.5. The gain is small: one more test program costs about 0.05 seconds. |
| 5 | The earlier form was tried on one crate (20,000 lines, 7,700 of them tests in its sources) and withdrawn. 160 of its 172 tests could move out; 12 could not without opening private state or counters that exist only for tests. While one test stays, Cargo still builds the second program, so a move that is not complete gains nothing. Complete, it took 0.45 seconds off that crate's 1.5 in the whole rebuild and a third off a real change of the crate (2.3 to 1.5), and it made 29 private items public, about 4.5 for each 1,000 lines moved: some 230 for the workspace, whose binary crate could not move its tests at all. What is kept: three libraries with no test in their sources no longer build an empty test program. The move was then counted on the largest crate (27,000 lines of code, 36,900 of tests in its sources) by making it on a copy: 454 private items had to be made public, 13 places could not move as they are written (123 tests rest on them), and a request that changed one test fell by 11 in a hundred of its instructions, the whole rebuild by 5. As five test programs a request in the smallest cost 0.6 seconds, but helpers shared between them were compiled in each (306 tests twice) and the whole rebuild rose by 3.5 in a hundred. |
| 6 | Carried out: the tests carry no debug information, and no crate of the workspace is optimised. Measured for debug information: without it the links of the whole rebuild fell from 6.7 to 3.7 and compiling changed little (16.6 to 15.8); the test programs fell from 2.7 GB to 0.7 GB. A failing test still prints the file and line of its panic. Measured for symbol names (`strip = "symbols"`): without them the 28 test programs of a whole build fell from 630 MB to 397 MB and their links from 2.94 to 2.74 seconds of one core, the two programs of a request that changes the lowest crate from 72.7 MB to 45.7 MB, and every test of the workspace run one at a time took the same time (60.75 and 60.70 seconds). Ten kinds of failing test (a failed assertion, an `unwrap` three calls deep, a panic in a third-party crate, in a thread and in a task, an abort, a stack overflow, a kill by a signal, a stop for time) gave the engine the same text with and without symbol names, since no workflow asks for a backtrace. A backtrace asked for by hand (`RUST_BACKTRACE=1`) names no function in such a program. Measured for optimisation: five crates of the workspace were built optimised so that tests that searched ran faster. After each of three real merges that changed the lowest crates, the whole rebuild cost 164, 174 and 221 seconds with them optimised and 89, 70 and 100 without. Once the tests that searched were replaced (principle 10), every test of the workspace run one at a time took 97.2 seconds with the five crates optimised and 102.9 without, so the optimisation was taken out. |
| 7 | Three libraries cost two to four times the others for each line. One suspected reason was wrong: the largest of them held the project's built web page (11 MB), and moving the page into a crate of its own did not make that library cheaper to compile (1.41 before, 1.45 after). The move is kept for principle 1: after the page is built again, the library's tests compile nothing. The reasons were then found by taking each suspect out and measuring the whole rebuild again. In two libraries it is the derives that generate the reading and writing of JSON: 496 of them in the largest of the three, about 1.9 seconds of the whole rebuild (the 245 that read cost about 1.6 of it), and 136 in another, about 1.05 seconds and 6 to 10 in a hundred of every link above it. In the third, the largest crate, it is the 36,900 lines of tests in its sources, about 1.5 seconds. None of the three is removed yet. A request's cost follows the lines of the program that holds the named test: about 4.0 thousand million instructions and 0.35 more for each 1,000 lines. |
| 8 | Built into the command of principle 1. Its reading of the sources finds the same 3,915 tests in the same 27 test programs as the test runner's own list, in 0.07 seconds for a request. It cannot see a test that a macro makes; the workspace has none. |
| 9 | The measure is written (`ci/whole_rebuild.py`, with a test of its own) and gives the hand-made numbers within one in a hundred on an idle machine. Running it before each merge and comparing with its history is not built. |
| 10 | Carried out for the tests that searched (six were replaced by direct tests) and for the tests that waited real time. The largest crate's 1,075 tests in its sources, run one at a time, took 32.4 and 32.5 seconds and take 25.7 and 22.8, after their repository was made once and copied, git's own maintenance was turned off in it, and the waits were taken out; 21,078 starts of git in 514 of them were the largest part of their processor time. The store compiled each statement again at its first step with a new value, because the bundled SQLite is built to plan by the values bound: with the plans kept and the statements cached, the tests of the crate that drives the store fell from 13.5 processor seconds to 9.8. |
