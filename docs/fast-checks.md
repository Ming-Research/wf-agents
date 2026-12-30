# Fast checks of a Rust project

How a Rust project is arranged and built so that a change is checked in seconds. The principles are written for any
Rust project. Each one is a hypothesis until the last section says a measurement holds it. When a measurement speaks
against a principle, this document is changed first and the code after it.

The document also keeps what the work on these checks found on the way, in other projects too, so that the next
project starts from it: what a request writes, what a second Rust project of another shape showed, what a compiler of
a project's own showed, and what the disk under the builds did. Each finding names the project it was measured on.

The results for persistent local directories below record the setup of those trials. The current GitHub builds and
what they reuse are described in `docs/testing.md`.

## What is asked

A fast check answers one request: a commit, and the names of some tests. The answer says whether each named test
passes. An agent asks after every small change, so one piece of work asks many times, and the answer must come in
seconds wherever in the project the change is.

A change of one crate can break the crates that use that crate. So the project is also judged by a second number:
what it costs to bring everything up to date after a one-line change of its lowest crate. This document calls that
number the whole rebuild.

## Direct checks

A project on GitHub can answer `run_tests` over ssh. In the installation's `install.toml`, write `ssh` and `slots` together.
Replace `example` with the installation's project name.

```toml
[projects.example.github.direct]
ssh = "builder"
slots = 2
reach_slots = 2 # optional, defaults to two
```

Use an ssh host name or alias made of ASCII letters, digits, dots, underscores and hyphens. It cannot start with a
hyphen or be `.` or `..`. Put the user, port and key in OpenSSH's configuration. A key only the ssh agent holds works
too, if the engine was started where the agent is. The engine uses noninteractive authentication and requires a known
host key. Give every project sharing a machine the same alias and the same positive counts for both kinds of slot.
Give the builder a separate account with no credentials or owner's files. Allow enough ssh sessions for the slots. Use
a Linux builder with Git, Python 3.9 or later, `pidfd_open`, `memfd_create` and `/proc`. For the GitHub repository
`owner/name`, prepare a bare repository at `wf-checks/owner/name.git` under that account's home. The engine runs from
the ssh login directory.

The ssh command includes a Python supervisor. It watches for the input pipe to close, takes in orphaned children
and stops them even if they changed session. Killing the ssh client or a single process group cannot do this.
Sending the supervisor with the request saves a separate installation and a second trip to stop a build.

In the project's `wf-agents.toml` on main, add one key to the existing table.

```toml
[ci.fast]
direct = "bin/check"
```

The value is one executable name or path on the builder. Install it outside the checkout under test.
If either side is absent the engine uses the fast workflow as before. A request naming a measurement, a workflow
or a job log stays hosted in full. Lot checks stay hosted. A batch can use [whole checks](direct-checks-and-batches.md#the-machine-command-and-the-published-record).

The engine checks the commit and budget as for a hosted request. Calls for one work take turns before
joining the machine queue. Once the engine accepts new settings, a change to the slot count wakes waiters
and applies to them too.
The engine takes a slot in arrival order, pushes the
commit to `refs/wf/<installation>/<work>/<commit>` in the bare repository and runs `bin/check run`. Git and the
command share an OpenSSH control socket. The connection stays open for ten idle minutes. The executable reads
one line of UTF-8 JSON on standard input. This example shortens the commit IDs.

```json
{"repository":"wf-checks/owner/name.git","installation":"00000000-0000-0000-0000-000000000001","work":7,"attempt":4,"call":"40c082383c485ac1948bc6dc56ed8356","commit":"abc…","base":"def…","tests":["unit::reads"],"checks":["lint"],"seconds":300,"test_seconds":13}
```

`work` is a number. `installation` is a UUID. The 32 hex digits of `call` identify the installation, work,
tool call and commit. A workflow rename does not change it. The supervisor takes the work lock and assigns
`attempt` from a counter in the bare repository for this installation and work. It starts at one and advances
on every run and removal. A retry gets a fresh number even after a restart. Use `call` to find a saved result.
`base` is the merge base of the requested commit and the engine's copy of the remote main.
`seconds` is the total test budget from `ci.fast.budget` or the tool, capped at the command limit in whole seconds.
`test_seconds` is the stop for one test from history, or `null` when there is none. Either list may be empty.
Treat names as data, including quotes and shell characters. The engine never puts them in a command line.

The installed command is trusted. Use a sandbox for the work's code, with no network, home directory or access
to other works. Mount the toolchain and main's build read-only. The command knows what the build needs mounted.
Keep a directory for each installation and work. Start it from a copy of main's build that shares blocks
and build at the same path each time (principle 2). Use the last passing commit or initially the base to find
changes. Build the changed files, the names asked for and what they depend on. Keep the last passing commit only
after success. A repeated call must be safe, even after a stop partway through. The wrapper locks the work while
the program runs. The engine may push the same ref and ask again after a restart. Save the finished JUnit
document and exit status together under `call` before replying. For a completed call return that same document
and status without building again. A new request has a new call even for the same commit and names.
Once the engine records the reading it replays its saved answer even if the branch now conflicts with main.

Print one JUnit XML document on stdout, including on failure. Exit zero for success and nonzero for failure.
Use the [fast result conventions](../crates/carry/src/host/github/results.rs). Name each test by its exact
`testcase` name and its unit by its `testsuite` name. Reserve the suite `checks` for one case per named check.
Times are seconds. Report a unit that did not build with a suite error and no testcases. Use `skipped` with a
reason for a test that did not run. Three properties directly under the root's `properties` are required exactly
once. Copy `call` to `wf.call` and the full commit ID actually checked to `wf.commit`. Give the nonnegative
count of files left for the full build as `wf.deferred`, including zero. The engine rejects the whole document
if any of these are missing, repeated or wrong. The example shortens the commit ID as above.

```xml
<testsuites>
  <properties>
    <property name="wf.call" value="40c082383c485ac1948bc6dc56ed8356"/>
    <property name="wf.commit" value="abc…"/>
    <property name="wf.deferred" value="3"/>
  </properties>
  <testsuite name="unit"><testcase name="unit::reads" time="0.21"/></testsuite>
  <testsuite name="checks"><testcase name="lint" time="1"><failure>missing import</failure></testcase></testsuite>
</testsuites>
```

The engine records one fast job named `direct` on `ssh/<alias>`. Its queue time is separate from the push and run.
There is no GitHub run number or step archive. The wrapper stops the command and its descendants at five minutes, at
`ci.fast.too_long` if shorter, or when the engine closes the request pipe. Allow time within that limit to report
where the build stopped. A command failure, timeout or unreadable result is reported to the caller. A command that
finds a request too large for the machine, or cannot finish it in time, exits with status 75: the engine then sends
the request to the hosted workflow, and the machine stays in use. If the push cannot reach the machine or ssh
disconnects before a result, the engine uses the hosted workflow if a runner is available. It records that choice
before dispatch so a restart follows the same workflow. If GitHub confirms that all runs of the call were cancelled,
the engine can retry it directly. With no runner configured it holds the request without choosing a workflow. It
announces the switch to hosted once and tries the machine again on the next request after a minute. If the connection
breaks after a verified document arrives, the test results stand but the command's verdict and completed run time are
unknown.

When the work ends the engine runs `bin/check remove` at every destination used by the work, even after a
settings change. Input has only `repository`, `installation`, `work` and a new `attempt` in the same form.
Remove the work directory, saved replies and refs under `refs/wf/<installation>/<work>/`. Leave the supervisor's
lock and last attempt number in the bare repository. Succeed if already absent. The engine reads only the exit
status and allows one minute for all removals, including the wait for slots. It logs a failed removal and
continues closing the work.

### The reach check

To ask the engine to check everything a change reaches, add this table on main. Leave it out to skip the check.

```toml
[ci.fast.reach]
checks = ["build-dependents", "test-dependents"]
too_long = "30m"
```

The engine checks the work's own `head` before its first review. It checks again after the reviews if the
head or the fast declaration has changed. A move of main alone does not count. The engine keeps the declaration
with the work. After a restart it uses the head and declaration the round began with.

Provide `bin/check reach` beside `bin/check run`. Use the same push, input, lock, saved reply and JUnit format.
The run of the engine's check takes the place of the tool call in `call`. The lists `tests` and `checks` are
empty. Start from `base` and `commit` and cover the whole change, including files a previous `run` left out.
Report all errors together. A pass needs exit status zero, a verified result with no failures or unbuilt units,
and `wf.deferred` equal to zero. The fast reading names the job `reach`. The command limit and `seconds` come
from `ci.fast.reach.too_long`. The five-minute limit of `run` does not apply.

Direct requests take priority. If any are waiting, or all `reach_slots` on the ssh alias are taken, the engine
tries the hosted workflow immediately. It also tries it where either side of the ssh setup is missing or the
connection fails. With no runner the engine can try the builder again. Once it dispatches, it follows the same
run across restarts, even while GitHub has yet to list it. A command that returns a failure gets no hosted retry.

An unreadable result, a lost exit status, a timeout, a missing hosted job or a check that never started
gives no verdict. The engine asks the hosted workflow once more on the same head, even if the first attempt
was hosted. A restart follows that retry. If neither attempt gives a verdict, the engine holds the work for
the owner and gives both reasons. When the owner lets the work go on, the engine asks for a fresh hosted
run. Only a failure goes to I1.

On GitHub the engine dispatches `ci.fast.workflow` on main for the same commit, with no named tests and
`ci.fast.reach.checks` as the checks input. Give one or more distinct job names. Every named job must pass.
The workflow has the same reach time limit. The list grants no names to `run_tests`. Only `ci.fast.checks`
does that. No tool selects the `reach` command.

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
6. A build on many cores costs more processor seconds than the same build on one core: 1.4 times on the build machine
   (528 against 372 for one whole build). Seconds are compared only between runs made the same way.
7. Before a kind of job is made cheaper, its runs are counted. In ten days this project merged 338 times and ran 4,904
   jobs of the fast check and 3,617 jobs of the check before a merge, four to a run. So what one fast job wastes is paid
   about fourteen times for each merge, and what the check before a merge wastes under three times.
8. The cold build is every member of the workspace compiled again from its start, with no incremental cache, the
   third-party crates kept built, on every core. It is the one time counted on every core: by its processor seconds,
   which follow the work done, and by the clock, since on an idle machine with processors to spare the chain of crates,
   each waiting for those it uses, bounds it. No job of CI builds this way: each builds from main's build with the
   compiler's cache on (`CARGO_INCREMENTAL=1`, the next section), so the cold build is the bound of a check whose change
   reaches the lowest crates, not what a check runs. It is not a build from nothing, which compiles the third-party
   crates too: on the build machine a build from nothing took 65 seconds by the clock. The cold build's baselines, on
   the NUC and on the build machine, are in `research/cold-build-measured.md`, "The baseline".

## Where the time goes

After a change, a build does three things, and a request needs nothing else:

1. It compiles again each crate the change reaches.
2. It compiles again each test program the change reaches.
3. It links each of those test programs.

Cargo's own work and the tests' own time come on top. A test program is one executable file that holds many tests.

These facts of Rust and Cargo decide the cost:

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
- An optimised profile optimises across the code units of a crate as it links them (ThinLTO inside the crate). With
  the compiler's cache on, a change of two units then makes rustc optimise and generate most of the crate's units
  again. `lto = "off"` leaves a change of two units at two units.
- rustc writes a crate's cache whole at every build of the crate, when nothing changed too: the graph of what depends
  on what, and the results it kept. No setting makes it write less of them. Cargo runs rustc for every crate above a
  changed one before it knows whether anything they use changed, rustc writes each library it compiled whole, and it
  links again each program it compiled, though the bytes that come out may be the bytes that were there.
- A line added to a file moves every line below it. Where the build keeps the place of each possible panic, as with
  debug assertions and overflow checks, the code below is generated again though nobody changed it.
- A value that many files use, such as the hash of a document that is compiled into the program, makes a change of
  the document a change of every code unit that uses the value.
- `debug = "line-tables-only"` is more than the table of lines: rustc still writes a record and a name for every
  function. The standard library comes built and brings its own debug information into every program. With
  `debug = false` Cargo has the linker strip all of it.

## The principles

1. **A request does only what the request needs.** It builds the test programs that hold the named tests and what
   those programs depend on. It builds or lists nothing of another part of the project, such as a web page, unless a
   named test needs that part. The lint of a request looks only at what differs from a commit whose whole lint
   passed: a finding in a file the change did not touch was there at that commit too. What a change can break in a
   file it did not touch is left to the check before the merge, where the record of past requests shows that to be
   rare; where the record shows a guard that reads every source red often at that check and cheap to run, the project
   may list it to run beside each request that names a test of its kind. A test whose process runs the others of its
   file too, as a page test does, is run after the tests before it in its file: the first test of a process pays for the
   file's start, so one named alone read 219 to 358 ms where in its place it read 72 ms
   (`research/page-test-position-measured.md`), and the time the check judges a new test by is the one it has in its
   place. The tests before it are the cost: at most a whole file, about 1.5 seconds a request on average over the page's
   files that are not nightly (worked out from the times of one full run, not measured on requests).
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
   names and no optimisation, except where a measurement shows that the named tests need one of them. The check
   before a merge uses the same settings, so that it builds on what the fast checks of the work left. Where the tests
   do need optimised code, the build still leaves out the optimisation across a crate's own code units at link time.
   A setting is chosen by the seconds of the build and of the tests together, over what recorded requests named: a
   setting that takes seconds off the build and puts more on the tests is no gain.
7. **No crate costs more for each line than the others without a known reason.** The table of the method below shows
   such a crate; the reason is found and removed, or written down.
8. **Nothing is built, loaded or started in order to find a test.** The command finds the test program of a named
   test by reading the sources: the modules in the test's name lead to the file that holds it. A test of another
   kind, such as a test of the web page, is found in the same way, by reading the test files for its name. Where a
   name is held by no test, the same reading gives the tests of the commit that have the closest names, up to three,
   which the command writes into its results as the root element's properties (`unfound`, then a `near` for each), in
   a file of its own, `rust-not-found.xml` or `page-not-found.xml`, so that the engine says them to whoever asked.
9. **The numbers are held by measuring.** Each night the project measures the whole rebuild at each commit main took
   since the last run that measured, and compares each step with its own history; a few recorded requests are to be held
   the same way. A merge that makes one of them grow is named, with the piece that grew.
10. **A test earns its seconds.** A test waits for no real time: where the code under test waits, the test moves a
    clock it holds, or a stand-in it ticks. A test that searches, by random histories or by every path within a bound,
    is kept only where its record shows that it caught defects no direct test held; otherwise direct tests of the
    cases it was written for take its place. A test that still takes long says why. This is what lets principle 6
    drop optimisation: the tests that need optimised code to finish are the ones that search.
11. **A request writes to the disk only what a later step reads.** Three kinds of bytes are told apart. What nothing
    reads is not written: a program that holds no named test, the part of main's build that a work never opens, a
    record of a cache that no later build asks for, a build directory that the job's own cleaning removes before the
    next run. What is read but need not last, such as the compiler's cache, is kept where a write is cheap. What a
    test writes while it runs is kept in memory. A cache that only grows has a rule for what leaves it.
12. **A cache is shown to be used.** A setting or a directory that is there does not show it. A build says which
    units it used again; that is read for a new work's first request, for a later request and for a request with
    nothing changed, and where the numbers say the cache did nothing, the reason is found before anything else is
    tuned.
13. **A tool of the project's own asks its cache only what changes its output.** Where a project is built by a
    compiler or a generator it owns, that tool's cache decides the cost of a request. A key that holds every byte of
    every source makes any change a change of everything. An output that holds the path of a source changes when
    the directory moves. Two spellings of one meaning make two outputs, and everything after them runs again.
14. **No step of such a tool works over the whole once for each part.** A step that looks at everything known so far
    each time one thing is added costs the square. It is found by counting calls and by a profile with the callers,
    not by reading the code, and it is mended by doing the work once and keeping the answer where the answer cannot
    change.

## What no check can hold

What many crates use should change seldom, because a change there reaches everything above. No tool can see that a
piece of code will change often, so this is not a principle. The measure of principle 9 shows when it slips.

## The bounds that remain

- The whole rebuild cannot fall below the reading of every line above the change, plus the links. Only less code
  above the change lowers this bound. Test code is usually the larger part of it.
- Many requests at once cannot be answered faster than the disk writes what they compile. Where the disk is the
  limit, the processor stands idle, and fewer processor seconds a request change nothing. The bound is moved by the
  storage the build directories are kept on and by how the filesystem writes, not by the project.
- A request that compiles a crate writes that crate's whole cache, and every crate above it writes its own. The bytes
  follow the lines of code the change reaches, not the size of the change. Only less code above the change, or
  storage that takes the bytes without a disk, lowers this bound.
- Each test program holds its own copy of every library it uses, and three quarters of the programs' machine code
  is such copies. What would hold the code once, a dynamic library, is paid for at every start of a program, and the
  test runner starts one for each test. The copies stay; fewer bytes come from building fewer programs for a request
  (principle 1) and from what each program carries (principle 6).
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
5. A cause is named only when taking it out moved the number. The suspected thing is taken out in the cheapest way,
   in a copy: a setting, a switch added to a copy of a tool's sources, a file put back at its old path. The number
   expected is written before the run. A number that misses is explained by another measurement, not by a second
   guess, and until one explains it the cause is called not found. Where a change must not alter what is built, the
   outputs with and without it are compared byte for byte.
6. A measured number that is itself out of the ordinary is not a cause. That a disk writes 60 MB a second was
   measured rightly and explained nothing: the question was why a disk made for 500 wrote 60 (the last section).
7. The tool that measures is checked against a count it does not make itself. A copying tool that was told to write
   past the system's cache did not do so and reported 5 GB a second; the kernel's own count of the disk showed 80 MB.
8. What a job writes is counted by tracing every write, rename, truncation and sync of all its processes, with a
   listing of sizes and hashes before and after. That gives what was written with the bytes it already had, what was
   deleted inside the job, and what was left. Whether something left is needed is shown by removing it and sending
   the next request: the same seconds and the same result say that nothing read it.
9. Who asks for a costly step is found by a counter at each calling place and a profile that records the callers.
   A profile of the step alone shows where the time is, not why.
10. Measuring writes too: the builds a measurement makes are kept in its runner's temporary directory, which the runner
    empties after the job, and what it wrote to the disk is counted with what the jobs wrote.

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
| 3 December 2026, by the measurement `rust-build`, before and after the modules of the largest crate that use nothing above them were made a crate beneath it (`carry_base`; `research/carry-lower-crate-measured.md`): a test file of the largest crate changed, four of its tests named | 3.97 before; 3.61 after, 0.37 less. Expected 0.40 to 0.47 less, worked out from the lines that leave the test program |
| The same: the code of a module that moved changed, the same four tests named | 3.81 before; 3.35 after |
| The same: a test file of a module that moved changed, three of its tests named | 2.67 before; 0.77 after |
| The same: the measurement's whole rebuild, which changes `third-party` and so compiles and links every test program and no library | 10.78 to 10.85 before; 10.90 to 10.96 after, 0.11 to 0.14 more: one more test program to link |

Agents request `cold-build` on the NUC to compare processor time for a cold build (How time is counted, 8).
The earlier measurements on the 14900K describe the former CI machine. Both machines' baselines and intervals
are in `research/cold-build-measured.md`, "The baseline".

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
(17 crates then; 20 now, with `third-party`, `page` and `carry_base`), on an idle machine:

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

What a request writes, measured on 2 December 2026 by tracing every write of each job (megabytes; the tests' own
files are in memory on the build machine and are not counted). The request changed one private function of the lowest
crate and named one test there and one in the largest crate.

| Job | Written | Of it |
|---|---|---|
| The fast check's test job as main ran it then | 5,161 | all 62 test programs linked again with the bytes they had 2,838; the dependency graphs of 77 compiles 1,284; the kept results 560; libraries 353 |
| The same request with principles 1 to 6 carried out | 742 | dependency graphs 297 and kept results 143 of 16 crates; libraries 172; the two test programs 75, with the bytes they had; metadata 54, half of it written and deleted |
| Its lint | 44 | clippy's caches 42 |
| The same request sent again | under 1 | |
| A new work's first request, test and lint | 960 and 286 | the copy from main's build 218 and 243, of which no step read 189 and 145 |
| After the work caught up with main, test and lint | 989 and 305 | |
| Main's two builds after a merge | 2,096 and 564 | |
| The check before a merge, test and lint | 3,323 and 694 | 1,576 of the test job is the tests' own files, in memory |

What those numbers showed. The 16 crates were compiled again because Cargo found a crate they use stale; it decides so
before rustc runs. No code of theirs was generated again, each library came out with 516 to 3,520 bytes changed and
each metadata file with 32 to 448, and yet each was written whole. Their dependency graphs came out almost wholly new:
under a tenth of the bytes stood where they had stood. Of the kept results two thirds stood. With those 16 caches
removed, the next request took 30 to 32 processor seconds instead of 4.6, so they are needed; they are not needed on
a disk. The only calls that made the filesystem write at once were the 16 renames of a new dependency graph over the
old one; no step of the job called `fsync`. The check before a merge writes 1.7 GB of caches into the work's
directory. When this was measured, that directory was removed after the merge and main's build compiled the same change
again. A later local workflow took over the merged work's build. Hosted checks now restore archives instead.

The test programs linked with line tables, taken apart: debug sections were 70 in a hundred of their bytes, machine
code 14, the names of symbols 10. Of the records of functions in one such program, 63 in a hundred belonged to the
workspace's own crates, 14 to the bundled SQLite, 12 to third-party crates and 9 to the standard library. A program of
ten lines built with no debug information still held 4.1 MB of the standard library's.

What the static linking of the test programs costs, measured the same day on the 28 test programs of one whole build,
without symbol names. Of their 282 MB of machine code, 217 MB stands in two or more programs; held once it would be
24 MB. One low crate of 7.7 MB of code stands in the programs as 88 MB; the bundled SQLite as 21 MB, the standard
library as 18 MB. Each way of copying less was built and run, every test one at a time on one core:

| Way | The 28 programs, MB | Their links | The two programs of a request that changes the lowest crate | Every test run | One start of a test program, ms |
|---|---|---|---|---|---|
| As built now | 397 | 2.74 | 0.30 for 45.7 MB | 60.7 | 0.59 |
| The standard library linked dynamically | 383 | 2.60 | 0.29 for 44.7 MB | 61.5 | 0.77 |
| The workspace's crates as one dynamic library | 84, and the library 84 | 1.71 | 0.60 for 107 MB | 129.7 | 14.4 |
| The same, the library's symbols bound inside it (`-Bsymbolic`) | the same | the same | the same | 69.1 | 1.68 |
| The linker folds identical functions (`--icf=all`) | 361 | 3.52 | 0.39 for 42.1 MB | 59.2 | 0.59 |
| The linker packs relative relocations (`-z pack-relative-relocs`) | 375 | 2.78 | 0.30 for 43.6 MB | 60.6 | 0.60 |
| Both of the last two | 341 | 3.59 | 0.39 for 40.1 MB | 59.0 | 0.60 |
| GNU ld in place of the toolchain's lld | 385 | 13.63 | 1.52 for 45.0 MB | 61.4 | 0.58 |

One dynamic library removes the copies and costs more than it saves. The test runner starts a process for each test,
3,987 of them, and each start of a program that uses the library resolves its symbols again: 96,524 of them, 87 in a
hundred of the start. Bound inside the library that is 2,561 and the run is still 8.5 seconds longer, against 1
second of links saved; and a request that changes any crate then links the whole library again, 107 MB where it
writes 46 now. rustc also refuses a dynamic library for each crate (a third-party crate would be in two of them), and
one library for all crates does not export the C functions of SQLite that the test programs call. One test program
for the workspace was worked out and not built: it would hold 90 MB of machine code, and every request would link it,
where the request above links 46 MB.

A second Rust project of another shape, measured the same way on 2 December 2026: Whitefoot's compiler, 345,000
lines in one crate, built optimised with debug assertions. Its fast check kept a directory for each work, copied from
main's. One request added a line to one function and named two tests of the library.

| Measured | Single-thread seconds |
|---|---|
| The request as the check ran it: build, the two tests, the static checks | 410: 369, 2.4, 38 |
| The build with the compiler's cache on (`CI` had turned it off; the workflow's comment said it was on) | 178 |
| The same with `lto = "off"` | 24.8 |
| Why: the change altered 2 of the crate's 256 code units; with ThinLTO inside the crate rustc generated 169 again, 124 of them the same bytes; with it off, 3 | |
| The same with optimisation level 2, and with 16 code units | 166, and 239: neither was the cause |
| What `lto = "off"` costs the tests: the two named tests; the walk of all conformance cases | 2.3 unchanged; 105 to 131 |
| Over 40 recorded requests, `lto = "off"` (worked out) | 320 more for the tests, 2,671 to 5,434 less for the builds |
| A new work's first request, in its own directory at its own path, cache on | 393: no unit of main's cache was used |
| The same directory put back at main's path | 177.5: the cache was used as on main |
| The same with every directory seen at one path (principle 2), cache on, `lto = "off"` | 25.1 |
| Building only the test program the named tests are in | 14.6 instead of 25.2 |
| The whole request with all of the above | 41.3 |
| The same statement written on a new line, and on a line that moves nothing below it: three places | 35.6, 69.2 and 51.8; 10.1, 17.3 and 10.5 |
| A merge that changed the language's specification, whose hash 18 files use; the same merge without that change | 190, 33 units changed; 105, 6 units |
| The runtime's C test programs, built in a directory the job's cleaning removed; kept | 41.7 each run; 10.3 |
| The static checks' clippy with the cache | 8.7 instead of 25, for 426 MB written a run instead of 19 |

With the cache on, a build of that crate with nothing changed wrote 1,223 MB: the dependency graph and the kept
results of all units, 1,015 MB, written whole with other bytes than before, and four test programs linked again with
the same bytes. After two builds of one kind in a row, 99.5 in a hundred of the dependency graph's blocks stood where
they had stood, and 3 MB would have turned the old file into the new; of the kept results 9 in a hundred stood. The
copy that makes a new work wrote 1,872 MB, of which the work's first two requests opened 1,115.

A compiler of the project's own, measured on 2 December 2026: two projects written in Whitefoot, Firn and Halo, whose
checks compile them with Whitefoot's compiler and then compile the result with clang as one whole program. The
compiler keeps a cache of its own. Changes were made only in copies of the compiler's sources.

| Measured | Single-thread seconds |
|---|---|
| Firn's test program built again after one changed line | 80: the checks of each module 1.4, from the cache; the check and lowering of all 39 modules as one program 49, the same as from nothing; clang 29 for 2 changed functions of 5,515 |
| Why all of it ran: the key of the whole program's output holds every byte of every source | a changed comment string ran the 49 again and gave the same output |
| The output named the sources' paths in 328 comment lines | in a directory at a new path the same change cost 80 instead of 51 |
| One comparison was written with its two sides the other way round | clang compiled the whole program, 30, to the same bytes |
| One rule's judgment ran again over every instance known so far each time instances were added: 1,403,432 judgments | the build 79.5; with a passed instance kept where nothing it rests on can still change, 565 judgments and 59.7 |
| Halo's program after seven changed lines: the list of all types of the program was collected again for each of 3,782 helper functions | the build 66.1; collected once, 23.5 |
| Both in one compiler, Firn's program | 83.5 to 54.8 |
| clang at `-O2`, `-O1` and `-O0`, build and tests together: Firn | 89, 76 and 78 |
| The same for Halo | 33, 31 and 56 |
| The program cut into one piece a function for clang: built after a change; from nothing | 27 to 45 instead of 59; 197 instead of 78 |

In each change of the compiler the built program was compared byte for byte and was the same, and the compiler's own
cases that expect the rule's rejection gave the same verdicts. The compiler's cache only grows: each request added
54 MB to a work's directory (544 MB to 1,085 MB in ten requests), and with every old record removed the next build
cost the same. The seed copied 489 MB of which the work's first two requests opened 86. Cut into pieces, each build
wrote 455 MB, 354 MB of it texts written to a temporary directory and removed. The tests of one job wrote 856 MB of
their own files, all in memory; one group of them kept its directory in a value that is never dropped, so every run
left about 30 MB behind, 200 directories and 5.4 GB by then.

The disk under the builds, a SATA disk made to write about 500 MB a second, measured on 2 December 2026 by writing
past the system's cache and reading the kernel's count.

| State | It wrote, MB a second |
|---|---|
| As found, trimmed once a week | 63 to 117 |
| After one trim by hand of all free space | 190 to 270; the first 2 GiB at over 400 |
| Some hours later, trimmed every hour, the machine idle | 493 to 496, for 8 GiB |

Reading was 460 to 520 throughout, and the disk's own record showed no fault and 5 in a hundred of its life used. In
the nine days before, the disk had taken 15.8 TB, 0.1 to 3.9 TB a day, more than its free space each day; the hours
of the writing matched the hours of the runners' jobs, and about 3.2 TB of it was written by the measurements
themselves. Whether a trim every hour holds the speed with the runners at full load is not measured yet.

What each principle rests on today:

| Principle | State |
|---|---|
| 1 | Measured in part: the request above compiled two test programs where the present check, on a directory another work left, compiled twelve crates. With principle 3 carried out, a build of only the tests named costs 0.6 to 4.6 seconds after a change of the lowest crate, where a build of everything costs 16.9. The command is written for Rust tests (`ci/fast_rust_tests.py`, with a test of its own): a request that changed one test of the largest crate and named four cost 4.2 to 4.6 seconds, 3.6 to 4.0 of them compiling that crate's 63,000 lines of code and tests; a request after a change of the lowest crate, naming one test there and one in the largest crate, 4.7 to 4.8; a request with nothing changed 0.3. The lint is a command of its own (`ci/fast_lint.py`): it checks the files and crates the change touched, clippy only the crates changed since their lint last passed in the work's directory, and the page's types as two projects, its sources and its tests. Through GitHub on the project's own runners, a request's tests and lint cost 0.5 to 8.1 seconds together (the table above); the workflows call both commands. |
| 2 | Measured, on the project's own runners too: in the work's own directory only what the work changed was compiled, and a new work's first request compiled only that. A copy by hard links held only for files a build replaces and never touches where they stand, and two kinds that it does touch were found, one at a time: the files rustc keeps for an optimised crate's link-time optimisation, and the metadata rustc keeps of a crate in its cache. The work's directory is now a clone of main's, made by the file system, so that no kind has to be known (`research/build-per-work-measured.md`). |
| 3 | Measured both ways. A build of the whole workspace compiled no third-party crate again. A build of one crate's test program alone, in a directory where everything was built, compiled 30 crates again, third-party ones among them, in 87 seconds; and one crate's tests did not compile alone, because a feature the tests need was only switched on by another crate. With the crate that names every feature, and a test of the workspace that holds its list, every build of one crate's tests or of one test program compiled nothing after a build of the whole workspace. As a dependency of the crates' code that crate put a feature of tests into the shipped program; as a dependency of their tests only, the shipped program is the same as before, byte for byte in size, and every test build still compiles nothing again. |
| 4 | Carried out and measured: 47 test programs under `tests/` became 13, every test kept, and a test of the workspace fails where a crate has a second one. Of the whole rebuild, the links fell from 3.7 to 2.7 and the test code from 10.4 to 9.5. The gain is small: one more test program costs about 0.05 seconds. |
| 5 | The earlier form was tried on one crate (20,000 lines, 7,700 of them tests in its sources) and withdrawn. 160 of its 172 tests could move out; 12 could not without opening private state or counters that exist only for tests. While one test stays, Cargo still builds the second program, so a move that is not complete gains nothing. Complete, it took 0.45 seconds off that crate's 1.5 in the whole rebuild and a third off a real change of the crate (2.3 to 1.5), and it made 29 private items public, about 4.5 for each 1,000 lines moved: some 230 for the workspace, whose binary crate could not move its tests at all. What is kept: three libraries with no test in their sources no longer build an empty test program. The move was then counted on the largest crate (27,000 lines of code, 36,900 of tests in its sources) by making it on a copy: 454 private items had to be made public, 13 places could not move as they are written (123 tests rest on them), and a request that changed one test fell by 11 in a hundred of its instructions, the whole rebuild by 5. As five test programs a request in the smallest cost 0.6 seconds, but helpers shared between them were compiled in each (306 tests twice) and the whole rebuild rose by 3.5 in a hundred. In place of the move, the modules of the largest crate whose code and tests use nothing of it above them were made a crate beneath it (principle 7). |
| 6 | Carried out: the tests carry no debug information, and no crate of the workspace is optimised. Measured for debug information: without it the links of the whole rebuild fell from 6.7 to 3.7 and compiling changed little (16.6 to 15.8); the test programs fell from 2.7 GB to 0.7 GB. A failing test still prints the file and line of its panic. Measured for symbol names (`strip = "symbols"`): without them the 28 test programs of a whole build fell from 630 MB to 397 MB and their links from 2.94 to 2.74 seconds of one core, the two programs of a request that changes the lowest crate from 72.7 MB to 45.7 MB, and every test of the workspace run one at a time took the same time (60.75 and 60.70 seconds). Ten kinds of failing test (a failed assertion, an `unwrap` three calls deep, a panic in a third-party crate, in a thread and in a task, an abort, a stack overflow, a kill by a signal, a stop for time) gave the engine the same text with and without symbol names, since no workflow asks for a backtrace. A backtrace asked for by hand (`RUST_BACKTRACE=1`) names no function in such a program. Measured for optimisation: five crates of the workspace were built optimised so that tests that searched ran faster. After each of three real merges that changed the lowest crates, the whole rebuild cost 164, 174 and 221 seconds with them optimised and 89, 70 and 100 without. Once the tests that searched were replaced (principle 10), every test of the workspace run one at a time took 97.2 seconds with the five crates optimised and 102.9 without, so the optimisation was taken out. |
| 7 | Three libraries cost two to four times the others for each line. One suspected reason was wrong: the largest of them held the project's built web page (11 MB), and moving the page into a crate of its own did not make that library cheaper to compile (1.41 before, 1.45 after). The move is kept for principle 1: after the page is built again, the library's tests compile nothing. The reasons were then found by taking each suspect out and measuring the whole rebuild again. In two libraries it is the derives that generate the reading and writing of JSON: 496 of them in the largest of the three, about 1.9 seconds of the whole rebuild (the 245 that read cost about 1.6 of it), and 136 in another, about 1.05 seconds and 6 to 10 in a hundred of every link above it. In the third, the largest crate, it is the 36,900 lines of tests in its sources, about 1.5 seconds. None of the three is removed. Of the third, the modules whose code and tests use nothing of it above them, 3,938 lines of code and 6,126 of tests, were made a crate beneath it, `carry_base` (`research/carry-lower-crate-measured.md`): a request that changed a test file of the largest crate and named four of its tests was expected to cost 0.40 to 0.47 less of its 3.96, and cost 0.37 less (3.97 to 3.61); the measurement's whole rebuild cost 0.11 to 0.14 more of its 10.8, the link of one more test program. The two libraries of the derives are as they were. A request's cost follows the lines of the program that holds the named test: about 4.0 thousand million instructions and 0.35 more for each 1,000 lines. |
| 8 | Built into the command of principle 1. Its reading of the sources finds the same 3,915 tests in the same 27 test programs as the test runner's own list, in 0.07 seconds for a request. It cannot see a test that a macro makes; the workspace has none. |
| 9 | The measure is written (`ci/whole_rebuild.py`, with a test of its own) and gives the hand-made numbers within one in a hundred on an idle machine. An agent can ask for it through the declared measurement `rust-build` (`measure/rust-build`, `ci/measure_rust_build.py`). It measures the whole rebuild, and, given a file and tests, one request of the fast check, on one core of the NUC, which only the engine's jobs run on, so it takes no gate. It measures them on the commit, on the commit the change began from, and on a twin of that commit, with each build directory in the runner's temporary directory, on the NUC's disk (`research/rust-build-scratch-measured.md`). The engine runs it in slices of 6, 6, 12, 24, ... rounds, and after each judges the `total` of each piece, `whole` and `request`, by the interval of its ratios to the base's round by round, until the piece is told apart or found within 2 in a hundred of it (`research/measurement-rounds-by-data.md`); one run of five rounds on 5 December 2026 took 850 seconds of its job, 472 of them its fixed part. Its numbers were first taken on 3 December 2026 (`research/carry-lower-crate-measured.md`): a run, five pairs of the base, its twin and the candidate, took 695 to 810 seconds of its job, and the noise, the twin's difference from the base, was 0.001 to 0.020 seconds for a request and 0.004 to 0.069 for the whole rebuild. Its whole rebuild changes the member the most members use, which is `third-party`, used only by tests: so it compiles and links every test program and no library, 10.6 to 10.8 seconds, where the whole rebuild after a change of `decide` is the 16.9 above. Each night it is run at each commit main took since the last run that measured (`.github/workflows/whole-rebuild.yml`, `ci/whole_rebuild_nightly.py`): one build of each commit, in one checkout and one build directory that follow the commits, under the machine's gate taken once for the night and not at all on a night with no commit, each commit by its own `ci/whole_rebuild.py`. The engine keeps the seconds of each step as a reading of that commit of main and judges them as it judges the steps of a fast request (the last section), so a merge that made a step slower is named once, with the work that merged it, and a rise at a commit no work merged is named with no work and listed by `wait`. A commit takes 22 to 30 seconds by the clock when the checkout is brought up to it from the commit before: in the trial of 3 December 2026 on the build machine, under the gate with no wait, three commits took 29.6, 21.9 and 30.1 seconds, of which the bringing up to date (30, 47 and 45 crates and test programs compiled, where a build from nothing, the third-party crates with it, took 65 seconds, and a cold build, which keeps them built, is in `research/cold-build-measured.md`) took 14.7, 7.1 and 15.2 and the measured build about 15 (`research/whole-rebuild-per-merge-measured.md`). Under the gate the total of one build swung 2.8 in a hundred over 15 readings of one commit, and five of the seven units of 0.5 seconds or more swung by 1.3 to 8.4 in a hundred; the other two, the binary's tests in its sources and carry's test program `all` (1.26 seconds together), by 10.2 and 11.7. The rule shows a jump that stays at the commit that made it where it is some five times the swing of the step, and a growth that begins after a steady stretch from about where it began; it does not show a growth that runs through the whole of the history, which the history calls usual, and its readings are kept in the engine for whoever looks (`research/step-line-on-nightly-readings-simulated.md`, a simulation of the rule, not readings of this project). A rise of those two units smaller than about 15 in a hundred of the unit, about 0.1 seconds, goes unseen, and the total does not show it either. The cold build (How time is counted, 8) is a mode of the measure, `--cold`, that changes no file: it removes what was built of every member and builds once on every core, with the times of each unit and when each library's metadata is ready. An agent asks for `cold-build` on the NUC, one piece per request, either the tests or Clippy (`measure/cold-build`, `ci/measure_cold_build.py`). The engine judges processor time to 3 in a hundred. Each piece's twin swing, and whether it lies within 3 in a hundred, is in `research/cold-build-measured.md`, "The baseline". The recorded requests are measured nowhere: the fast check's own steps are judged by their history, but a fixed request is not run before each merge or each night, so a merge that makes one of them grow is not named. Another declared measurement, `test-instructions` (`measure/test-instructions`, `ci/measure_test_instructions.py`), counts the instructions each named Rust test retires in user space on the NUC, one piece for each test, through the same workflow and judgment; the first NUC validation checked paired readings of the same commit, a loop of known length and an exit-only program (`research/test-instructions-measured.md`). |
| 10 | Carried out for the tests that searched (six were replaced by direct tests) and for the tests that waited real time. The largest crate's 1,075 tests in its sources, run one at a time, took 32.4 and 32.5 seconds and take 25.7 and 22.8, after their repository was made once and copied, git's own maintenance was turned off in it, and the waits were taken out; 21,078 starts of git in 514 of them were the largest part of their processor time. The store compiled each statement again at its first step with a new value, because the bundled SQLite is built to plan by the values bound: with the plans kept and the statements cached, the tests of the crate that drives the store fell from 13.5 processor seconds to 9.8. |
| 11 | Measured, and carried out in part. Carried out: only the test programs that hold a named test are built and linked (5,161 MB to 742 MB for the request above), the tests' own files are in memory, and the test programs carry no debug information and no symbol names. Not carried out: the build directories are still on the disk, where 8 loops answered 16.2 requests a minute against 98.6 with the directories in memory; the copy that makes a new work still copies what no step reads; the check before a merge and main's build compile the same change twice. |
| 12 | Measured on Whitefoot, where three things each took the cache's use away and none was seen from the settings: `CI` turned it off, the crate's own ThinLTO generated most units again, and each work's own path made a new work's first request compile everything. Here the path is one for every work, and the trial on the runners showed a new work's first request compile only what it changed. A standing check that reads the units used again is not built. |
| 13 | Measured on Firn and Halo, in copies of the compiler; nothing of it is changed in that compiler yet. |
| 14 | Measured in copies of the compiler, with the built programs the same byte for byte: 79.5 to 59.7 seconds for one, 66.1 to 23.5 for the other. Not changed in that compiler yet. |

## What the engine compares of real requests

Principle 9 compares recorded requests made in fixed conditions. Beside it the engine compares the requests agents really
make, for the cases a fixed request cannot show: a step that a merge made slower in the requests of every work after it.
Each command of a hosted request writes the single-thread seconds of its steps into a file, `<command>.seconds.csv`, in the
directory of its job (`ci/fast_rust_tests.py`, `ci/fast_page_tests.py` and `ci/fast_lint.py` say which steps), and the
engine keeps them with the run, with the machine the run's job ran on and the commit of main the run's commit stood on,
as git gives it in the engine's clone. They are kept with the run, not worked out at each judgment: working them out for
every run kept took 95.7 s against the 0.5 s a hundredth of a fast job allows (`research/fast-step-bases-measured.md`).
A step that the commands got by taking one count of processor time from another can come out a little under nothing, as
the kernel counts in ticks; it is written as nothing, because the engine refuses a file with a number under nothing as a
whole, and a step that ran is not left out for it.

The fast `rust-workspace-lint` job reports its steps in `rust-workspace-lint/rust-workspace-lint.seconds.csv`
in `test-results-rust-workspace-lint`, and whether each step ended well in `rust-workspace-lint.status.csv` beside it: a
step that exited with other than 0 or could not run is `failed`. It includes the steps that ran before the job ended and
uses `rust-workspace-lint` as its command name so the workspace and change-based lint have separate histories.

Each GitHub-hosted job that reports steps uploads `<job>/machine.csv` in the same artifact, beside its timing files
(decision `a-hosted-job-reports-its-machine-beside-its-step-times`). The file has the header
`cpu,architecture,vcpus,image,version` and one CSV row. It names the CPU model, runner architecture, positive count of
online vCPUs, runner image name and complete image version. The last four fields each hold one token. GitHub's release tag
can omit a component of the image version. The engine uses the full version from the runner's `ImageVersion` variable.
If recording the machine fails, GitHub logs the failure and the job still uploads the results of its checks and tests.

For each timing file, the engine uses the machine report in its immediate directory within the same artifact. The first
directory in the path must match exactly one job of the run. If the reports paired with a job's timings name different
machines, the engine excludes that job's steps from history comparisons. On self-hosted runners the declared runner label
gives the machine. The engine keeps timings when the machine is unknown, including in older artifacts that have no report.
The fast check result names the affected job and gives the reason. The merge check includes the same note for a passing
first check.

Requests differ in what they change and which tests they name, so a request's total is not what finds the merge that made a step slower (the next section says what it is compared for). Only a step whose
seconds do not depend on the tests named is written (the run of the tests themselves is each test's own time, in the
JUnit), and it is compared with the same step of the same project on the same machine, for the compiling and the linking
the same crate or file. The runs are grouped by the commit of main they stood on, in the order the commits were made; a
step is slower from the earliest group from which every group, two at least, is past the line of the history of the
groups before it (decision `a-line-comes-from-the-history-of-its-kind`), and it is said with the merge that made that
commit, however long the step has been slower when the runs are looked at. The line is the larger of two: the line of the
groups' medians, and the line of every run of those groups, since the runs of one commit swing far more than their
median (the format step ran from 25 to 2,897 ms on the engine's own records, and the median of its commits stood
within a few hundredths of a second of each other), so that a median that stays where single runs of the history went is
not a slower step (`research/step-line-on-runs-measured.md`). The format step of a lint has a unit for a format of
every crate (`whole`) and one for the changed files alone (`changed`), so that each has a history of its own. A step only
the fast workflow's runs read is said where its medians rose 0.5 s or more, as a smaller rise is too small to act on; a
step a nightly workflow measured is said however small its rise. Where each group is one run, as a nightly reading is, the
two lines are one. A step with fewer than 19 groups before that
commit is not judged, and the groups are those of the newest 200 commits of main a project's runs stood on, so that what a
judgment costs does not grow with the runs kept (`research/fast-step-bases-measured.md`). The engine says it in an
observation of the project whose runs were slower, for its architect; it holds no work for it, since what a request costs follows what the work changed
(decision `the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit`).

One rise is said once (decision `a-slower-step-is-said-once-to-the-project-whose-runs-were-slower`). What was said of a
step holds for that step on every machine that has 19 commits before the commit it was said from. Its size is what the
commits since that commit took on the machine it was said of, over what the commits before took: the median of the first
2, which said it, or where larger the median of those of the first 19 that are not past that by more than the swing of
the history before (its line less its median, or nothing where the line stands under it, as of two commits), since a
commit past that is a further rise. While it holds, the step is
said again only where its latest commits, two at least, are each past the level before times the largest such size, plus
the distance of the history's line from its median, and their median is past the level said by 0.5 s or more (the floor
again not for a nightly step). The words then give the level said and the observation that said it. It stops holding
once 19 commits since that commit have a median nearer the level before than the level said, and the step is judged as
if nothing had been said. Three limits follow. A second cause that stays under the level said is not said apart. A step
that swings widely needs a larger further rise. A step fixed and then slow again to the same level is often not said
again, since the slow commits of before lift the history's line (`research/slow-step-repeats-replayed.md`).

Only the seconds of a step that ended well are judged, both in the history that draws the line and in the groups it is
compared with: the seconds of a step that stopped are the time it took to stop, as the 12.2 to 12.4 s of each `proof`
step of a run whose Lean build failed were. The project may say how a step ended in a file beside its file of seconds,
`<command>.status.csv`, with the header `command,step,unit,status` (a nightly run's has the commit first, as its file of
seconds does) and a row for a step: `ok` for a step that ran to its end and exited with 0, `failed` for one that stopped or
exited otherwise. A row is joined to the row of seconds of the same directory, command, step and unit; a row that says `ok`
for a step no file of seconds beside it has refuses the file with its line, as a bad file of budgets is refused, and one
that says `failed` joins nothing, as a step may stop before its time is taken. It is a file of its own, not a column of the
file of seconds, so that the engine that reads the files of a run before it knew the file reads them as it did. A step the
project says nothing of counts where its job passed: a run of the workflow has the result of each job with its jobs, and
a step names its job, and a step kept before it named its job counts where every job of its run passed; a reading of main
from a nightly run has no jobs, and its step keeps the result of its job. A job that was cancelled, skipped or not kept is
no pass. The seconds of a step that is not judged are kept in the records. The observation says how many commits of main
the step stayed past the line at, how many runs of them it judged and which (the newest eight, with the job that reported
the step and its result), and how many runs it left out and which, and that it is no verdict against a budget. The
scripts of this repository that report steps, `ci/fast_rust_tests.py`, `ci/fast_page_tests.py`, `ci/fast_lint.py`,
`ci/whole_rebuild_nightly.py` and the action `rust-workspace-lint`, write their status files; the steps that build are
`failed` where a program was not built, and a test that failed is no step.

A project may also give its steps a budget: a file ending `.budgets.csv` in the same artifact as the files of seconds, with
the header `command,step,unit,budget`, a row for each step it budgets, and the seconds the step may take, in the unit the
`seconds` of that step are in. The engine joins a row to the steps of the same command, step and unit in the run's files,
whichever job's they are, and compares the two itself; it does not read the project's own verdict or its table of budgets,
and a project that writes no such file is not judged (decision `a-steps-budgets-are-given-in-a-file-of-their-own-beside-the-seconds`). The result of a request of the fast workflow says each step that has
a budget, with its seconds and whether it was over; a step with none is not said, being many, and is in the records. The
check before a merge says, in an observation of the last work of the lot, each step of the full workflows that was over its
budget, naming the lot's works where it judged more than one, since the full workflows run on the lot's last commit and
cannot say which work made the step slow; and, where every job of every run passed, each budget that no step of the run
matches, since a name or a unit written wrong judges nothing. Neither fails or holds the commit: a step a little over its
budget on one machine is within it on another, and a red the work did not make is not sent back (decision
`a-red-the-change-did-not-make-is-not-sent-back`). The budget is not kept in the records: nothing reads it there.

Beside the steps of requests, the engine reads the steps of a nightly workflow of the project that reports them
(`ci.nightly.step_seconds` of the declaration): a file `<job>.seconds.csv` in the run's artifact whose rows name, before
the command, the commit of main each was measured at. Each commit is a reading of its own, kept once with that commit's
time and the work whose merge made it, in the table of the runs, beside those of the works but with no work (a reading of
main); the machine is the one the job that reported it ran on. A step is judged by the one history of the same project,
machine, command, step and unit, of whichever kind of run read it, so that the readings of `whole-rebuild` and those of
`rust`, `page`, `lint` and `rust-workspace-lint` share none. A rise at a commit no work merged is said too, with no work,
and `wait` lists it. A workflow whose run failed after it measured some commits keeps the rows it uploaded, since what
was measured is kept whatever the red says of the rest, and a run whose seconds cannot be read is said by the reading of the workflow, which names
the run and why, until a later run is read.

This is not measured yet: no request has been read in this way. The groups may hold too few requests for their median to
be steady, and two groups may be too few or too many for a run of slow groups; both are judged on the records of the
first weeks. Nor has the engine read a run of the nightly workflow: the script was tried on three commits of main through
the measure workflow (`research/whole-rebuild-per-merge-measured.md`, "A trial of the nightly script"), and what it wrote
is read by the tests of the reading, but the first nights' runs are still to come.

## What the engine says of slow requests

A step that did not change can still make the fast check slow: Whitefoot's fast check took 43 requests with a mean wait for
a runner of 2.3 s on 4 December 2026 and 836 requests, 1,956 jobs and a mean wait of 33 s on 7 December, because agents
named the tests that walk the whole corpus, and no step was slower (a query of the engine's records). So the engine also judges the requests, each project by its own history and each machine by its
own (decision `a-ci-machines-load-is-judged-from-the-engines-own-waits-and-jobs`), with the same line as every other
history (`history::line`: twice the largest value after the top twentieth is set aside, less the median; judged only from 19
values of 19 separate hours):

- A request's run time is how long its jobs ran, each counted from when GitHub created it, so a wait for a runner is not
  in it: the time during which some job of the request ran, where jobs that ran at once count once. A job that waits for
  another to end is created then, so it adds only its own run. The one limit: where a job waits for another job that had
  waited for a runner, and a job it does not wait for overlaps the waiting job's run, whether that run is placed with
  the wait or without it, the run time can be more or less than it would be without that wait. The current fast workflow
  has no such job: none of its jobs waits for another (`.github/workflows/fast.yml` has no `needs`). A request with a job
  cut off before it judged the code, as one GitHub cancels at its time limit, has no known run time: it is left out of
  every history of run times and past no line, while the seconds its jobs held a runner still count. When a request's
  reading arrives, it is judged against the run times of the project's earlier requests that named the same checks, and
  the project's fast job seconds of the hour it is in, on the machine, against the same hour's seconds of the earlier
  hours. Each past its line can add its own observation, of the project of the work, which `wait` lists: one that a
  request ran long, and one that the project's fast checks took much of the machine in an hour, which is all an hour of
  many requests of the usual weight is. The hour is judged as it stands, so it can only be low.
- Each is said once per matter: a request by project, machine, the checks it named and its longest job; an hour by
  project, machine and the job that took most of it. The jobs of a matrix, whose names differ only in a trailing ` (…)`,
  are one job. What was said stands whether or not its observation was handled. It is said again when the value passes
  the one left standing by as much as its line was past its median, when the hour's number of requests or their median
  run is newly past its line, or when the matter has ended: 19 hours in a row with a request of its history (the same
  checks for a request, any request of the project for an hour) had no value past the line it was judged by with that job
  first. A further report names the earlier observation, the level it left standing and why.
- A request's report gives its run time, its wait, the line, the checks it named and how many tests it named by name (or
  that no call asked for it, and how many tests its results list) and its longest jobs. An hour's report gives the number of requests and works, whether there were more requests or longer ones, and the time by
  job with the number of jobs and works. At most `LISTED` (20) jobs are listed, with the number left out and where to
  read the rest.
- The observation of a queue says why: for the machine's last hour, the seconds of the fast jobs of each project, of the
  full workflows and of the measurements' turns, each said against its own earlier hours as past its line, within it, or
  not judged for want of hours, so that more requests, heavier ones and other jobs can be told apart. It is worked out from the records when the queue is judged, not from
  what a reading kept, since a job that came after the last fast reading counts.
- A request whose jobs name no machine (28 of Whitefoot's 1,224 recorded requests) is judged by neither rule, since a
  report is of a machine; the engine says nothing of it.
- The result of `run_tests` has one more paragraph after its head where the request ran past the project's line, or waited
  for a runner past the line the machine's queue observation uses; the paragraph says its seconds, the usual ones and,
  for each test the request named that earlier requests also asked for, the median run time of those requests. A request
  within both lines gets the result it had before.

No declaration of tests that must not be named in the fast check is added: the declared budget (`ci.fast.budget`) already
refuses a request by the median of each test's own times in the project's earlier fast runs, and a list kept by hand would
fall behind the tests written after it. The budget is each project's own, and the default of 10 minutes lets a test of
150 s through; a project that wants seconds sets it so.
