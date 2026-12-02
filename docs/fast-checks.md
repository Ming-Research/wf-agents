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
   named test needs that part.
2. **Each piece of work has its own build directory.** The directory is kept between the requests of the work and
   begins as a copy of the finished build of the main branch. A request then compiles only what the work changed.
3. **Third-party crates are compiled once.** Their features are the same whichever part of the project is built, so
   no request compiles a third-party crate again. Cargo chooses a third-party crate's features from the crates being
   built, so a build of one crate alone asks for other features than a build of the whole workspace, and compiles the
   third-party crates and every crate above them a second time. One crate of the workspace therefore names every
   third-party crate with all the features the workspace uses, every other crate depends on that one for its tests,
   and a check holds the list. The dependency is for tests only, so that a feature only tests use does not reach the
   program the project ships.
4. **A crate has one test program.** Each file under the crate's `tests/` directory is a module of that one program,
   not a program of its own; tests that start the project's built binary are modules of it too. A check counts the
   test programs of each crate. Until principle 5 is carried out, a crate with tests in its source files has a second
   program, the one Cargo builds from the library.
5. **Tests are compiled apart from the code they test.** The tests of a crate live in the crate's test program and
   use the crate through what the crate makes public, so the crate's own code is compiled once.
6. **The fast check uses the build settings that cost the fewest seconds.** It carries no debug information and no
   optimisation, except where a measurement shows that the named tests need one of them. The check before a merge
   uses the same settings, so that it builds on what the fast checks of the work left.
7. **No crate costs more for each line than the others without a known reason.** The table of the method below shows
   such a crate; the reason is found and removed, or written down.
8. **The name of a test says which test program holds the test.** Nothing is built in order to find a test.
9. **The numbers are held by measuring.** Before each merge the project measures the whole rebuild and a few recorded
   requests, and compares each with its own history. A merge that makes one of them grow is named, with the piece that
   grew.

## What no check can hold

What many crates use should change seldom, because a change there reaches everything above. No tool can see that a
piece of code will change often, so this is not a principle. The measure of principle 9 shows when it slips.

## The bounds that remain

- The whole rebuild cannot fall below the reading of every line above the change, plus the links. Only less code
  above the change lowers this bound. Test code is usually the larger part of it.
- Another language does not remove the bound by itself. Go was measured the same way: it also compiles again every
  package above a change, and it keeps no cache inside a package.

## The method

1. Take one real request of a finished piece of work. Run each piece of the check once, on one core, and write down
   each piece's seconds.
2. For each crate, add one unused private function, build again everything that became stale, on one core, and write
   down which crates and test programs were built and their seconds. The script `docs/whole_rebuild.py` does this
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
| With principles 3 and 4 carried out and no debug information: the whole rebuild after one private function added to the lowest crate | 16.9 |
| The same change, building only the lowest crate's own tests | 0.6 |
| The same change, building only the tests of the largest crate, which stands above ten others | 3.9 to 4.6 |
| One real request (a test file of the largest crate changed, four tests named), in the work's own directory | 5.6: compiling 3.7, links 0.8, the tests 0.45, Cargo 0.5, listing the tests 0.2 |

What each principle rests on today:

| Principle | State |
|---|---|
| 1 | Measured in part: the request above compiled two test programs where the present check, on a directory another work left, compiled twelve crates. With principle 3 carried out, a build of only the tests named costs 0.6 to 4.6 seconds after a change of the lowest crate, where a build of everything costs 16.9. The command that does this for a request is not written yet. |
| 2 | Measured: in the work's own directory only what the work changed was compiled. |
| 3 | Measured both ways. A build of the whole workspace compiled no third-party crate again. A build of one crate's test program alone, in a directory where everything was built, compiled 30 crates again, third-party ones among them, in 87 seconds; and one crate's tests did not compile alone, because a feature the tests need was only switched on by another crate. With the crate that names every feature, and a test of the workspace that holds its list, every build of one crate's tests or of one test program compiled nothing after a build of the whole workspace. As a dependency of the crates' code that crate put a feature of tests into the shipped program; as a dependency of their tests only, the shipped program is the same as before, byte for byte in size, and every test build still compiles nothing again. |
| 4 | Carried out and measured: 47 test programs under `tests/` became 13, every test kept, and a test of the workspace fails where a crate has a second one. Of the whole rebuild, the links fell from 3.7 to 2.7 and the test code from 10.4 to 9.5. The gain is small: one more test program costs about 0.05 seconds. |
| 5 | Not measured. Expected to take about 3 seconds off the test code of the whole rebuild. |
| 6 | Measured for debug information: without it the links of the whole rebuild fell from 6.7 to 3.7 and compiling changed little (16.6 to 15.8); the test programs fell from 2.7 GB to 0.7 GB. A failing test still prints the file and line of its panic; its backtrace names the functions without their lines. Measured for optimisation: five crates of the workspace are built optimised so that a few heavy tests run faster, and after a real merge's change the whole rebuild cost 162 seconds with them optimised and 69 without. Which tests need the optimisation, and how much slower they run without it, is not measured yet. |
| 7 | Three libraries cost two to four times the others for each line; the reasons are not found yet. |
| 8 | Not built. |
| 9 | The measure is written (`docs/whole_rebuild.py`, with a test of its own) and gives the hand-made numbers within one in a hundred on an idle machine. Running it before each merge and comparing with its history is not built. |
