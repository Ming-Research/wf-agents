# Testing

How wf-agents itself is kept right: the tests of its suite, layer by layer; each cell's words, tried on real works;
runs that bring rare cases about on purpose; an installation that shows every state of the page; and trials on the real
installation. How the engine runs a project's tests for its works is the engine's, in the decisions of its tools and
its host. The layers of the suite and the scripts that stand in for agents are built; what is not is said at the end
of each part.

## The layers of the suite

1. A test guards: it runs in CI at every change, the suite at the check before each merge and once for each pull
   request that is not a work's, when it is opened as ready for review or made ready for review, and fails on a
   fault of its kind from then on. What no test of the suite judges is
   judged otherwise: a cell's words on real works (10), the page by the owner (16 to 21), what rounds cost in trials
   (22 to 32). A look guards nothing until what it found is a test.

   How long each test and job of a merged check took is kept with its work, each test with the machine it ran on. A
   test's longest time, and whether the tests main already has took longer together than the history of their own
   machine says, which sends the work back at the check before a merge, are judged by that history, not by a number set
   by hand (decision a-check-is-sent-back-where-the-tests-main-has-took-longer-on-their-machine). A test new to the
   project (one no merged check has, by its unit and its name, so a renamed or moved test is new) is judged by the limit
   the declaration writes for one test (`test_too_long` of `[ci]`, 200 ms here): where the full workflows read it over
   the limit, the check before the merge runs it again by name twice, and sends the work back where all three readings
   are over (decision a-new-test-over-the-line-in-three-readings-fails-the-merge-check). A test run again by name is
   the first test of its process and pays the process's first-time cost: the Settings page test that sets a project's
   slots to 0 read 0.115 s among the tests of its file and 0.241 s named alone (runs 50467295587 and 50467297639). A
   page test named is therefore run in its place in its file, after the tests before it, as the full workflows ran it
   (decision a-named-page-test-runs-after-the-tests-before-it-in-its-file). The first test of a file still pays the
   file's start: the harness of the Settings page tests draws each file's page twice before the file's first test
   (`pageOfThisFile`), typing in its first box and pressing its first button, so that the first test reads as the others
   do (a second draw still reads faster than the first), which one draw of the view with no typed value and no press did
   not do in the Running and Dock files (`research/page-test-first-in-file-warm-up.md`). A new test put first in a file
   that does not warm its page reads so in every reading, in its place or not. A Settings page test draws only the part
   of the page it asserts: the harness fails a test whose page has over `MOST_NODES` (600) nodes unless the test says it
   needs the whole page. Where a test is over the limit on main's head too, in three readings there as on the commit,
   which a record of an earlier check or the check's runs there give, it was slow on main already, however it reached
   main: it neither fails nor holds the work, and main is reported red with what it took, until a reading of it within
   the limit (decision a-red-of-a-test-for-its-time-ends-only-by-a-reading-within-the-limit). One that takes the limit
   or less in any reading on main's head is one the work made slow, and still sends the work back (decision
   a-test-slow-on-mains-head-too-does-not-hold-a-work). A pull request that is not a work's is held to
   the same limit by its run of the full workflow, in three readings too: where a test the sources of its base do not
   hold passed and took longer, the job `limit-again` runs it again twice, each on a machine of its own, and `check` fails
   the run where all three readings are over, or a run again failed it or did not read it (`ci/new_test_limit.py`;
   decision a-pull-request-is-held-to-the-limit-of-a-new-test-by-its-full-run). The answer is to make the test faster, do
   its work in memory, or move it to a nightly group.

   What each step of a fast request took is kept with the request, and what each step of the whole rebuild took at
   each commit of main, which the nightly measurement reports, with that commit; a step that a merge made slower is
   said by the history of the same step on the same machine (`docs/fast-checks.md`, the last section; decision
   `the-seconds-of-each-step-are-judged-by-the-history-of-the-same-step-and-unit`).

   GitHub hosts the checks. The fast, full and nightly jobs restore separate lint and test builds from the
   default branch (decision hosted-checks-restore-builds-by-role). The workflow `work-builds.yml` warms those builds
   after a push to main. Running it by hand warms the selected ref from its own head. Only that workflow saves
   the builds. The requested commit can differ from the branch on which the engine dispatches a check.
   Checks prefer the same workspace manifest and lock. When these change, they can reuse a build of the same
   role, platform, Rust toolchain and Cargo settings. Cargo checks which inputs changed. A warm build skips
   that fallback so old dependencies do not accumulate in the archives.
   Each Rust archive also holds `client/dist`. The hosted action keeps it only for the same Git tree of
   `client/` and Node package key. The Rust jobs check the page's source stamp before reusing it. The separate
   page job always builds from source.
   Cargo still uses file times for the directory watched by the store's build script. Before building, the
   hosted action records the names and content hashes of the migrations in the build directory. Only an
   exact match lets it give the directory and its files the cached record's time on a fresh checkout.

   A fast run does only what the request needs (`docs/fast-checks.md`). The command `ci/fast_rust_tests.py` builds only
   the programs holding named Rust tests. The workflow installs Chromium only for names passed on to
   `ci/fast_page_tests.py`. The command `ci/fast_lint.py` checks changes against the restored whole lint's commit
   where git can read it, or checks everything when it cannot. The full workflow and its fast recheck share
   `rust-workspace-lint`, which checks Rust formatting and runs Clippy across the workspace with its page build ready.
   The ordinary `lint` job keeps its change-based scope. A merge check runs again the named checks that failed and
   uses the same names on main and on earlier commits of a lot. Beside the tests a request names, the workflow runs the
   tests the groups of `.config/nightly.toml` list under `requests`: the guard of defaults of the Rust sources where a
   Rust test is named, and that of the page where a page test is named, each given to its command by the option
   `--also` and only where the commit has the option and the script of the groups has the command that lists them
   (decision the-guards-of-defaults-run-beside-a-fast-request-that-names-a-test-of-their-kind). A test the run
   reports that the request did not name is not counted, and the engine says it where it did not pass, as it says each
   unit not built that no named test says.

   When starting a fast check by hand, enter one complete test name per line. The final line break is optional.
   A test name with an actual line break cannot be selected by name. A literal backslash followed by `n` is part of
   a single-line name. Find each exact name under `What became of each name` in the test job log. A successful job can
   still contain a name that did not match a test.

   The suite is in two parts. The tests of the groups in `.config/nightly.toml` run every week on main (the workflow
   `nightly.yml`, which the engine starts and which calls the full workflow with every group), and before a merge only
   where the change touches what the group reads (its `paths`); every other test runs before every merge. A group is made of tests that are too
   slow to run before every merge and are needed all the same; its `why` says what it catches that no test run before
   every merge does. Moving a test into a group is a line of that file in a change's diff, which the test review sees
   and asks about as it asks of any test. The file is judged by `.config/nightly_groups.py check`, run by a test of
   the suite (`crates/carry/tests/all/workflows.rs`) along with the script's own cases, and each group's nextest
   filtersets are checked by the full workflow to match a test, so that a test renamed shows at the change that
   renames it. The full workflow writes the tests of the groups that it ran into files ending `nightly-tests.txt` in its
   results, which the check before a merge reads, so that a test a change adds to a group is not judged by the limit
   above (decision a-nightly-test-is-not-judged-by-the-limit-of-the-merge-check). A weekly run that fails is a red
   main, as the engine reads it (decision the-engine-reads-the-nightly-workflows-of-a-project). Of the nightly
   workflow the declaration names in `ci.nightly.tests` (this repository's `nightly.yml`), the engine also keeps the
   list of the tests of each whole run, with each test's result, seconds and machine, in `nightly_lists` and
   `nightly_tests`: it is the only record of how long the tests of the groups take in a week no merge touched them, and
   it is what tells the tests main has now, which the view `tests_on_main` gives, from the names `tests_ever_reported`
   keeps for ever, runs of the works' branches included; a name for `run_tests` is taken from the view (decision
   the-names-of-tests-that-are-gone-stay-and-the-latest-nightly-list-tells-the-tests-main-has). A name an engineer
   gives that no test of the commit has is answered, beneath its line, with the closest names of the commit's own
   tests, which the runners write (decision a-runner-says-the-near-names-of-a-name-it-has-no-test-of). A run that left a unit
   unbuilt, or a job red with no test to say why, has no list; the whole rebuild's cases are measurements and no list.
   Nightly seconds are kept apart from `timed_tests`, whose times the limit above is drawn from.

2. A fault, wherever it is found (by a review, in a trial, by the owner on the page), is first written as a test that
   fails on it, at the layer below that catches its kind, and only then fixed. Where that layer checks properties, it
   is written as a property, which says what the rule protects and so catches the fault's kin, not its one case. The
   test is written where the fault was seen (principle a-defect-is-seen-before-it-is-fixed). A fault of a cell's words
   is traced in forks of the round it showed in before the words change (27).

3. **Each rule, by example.** Every part of the system (the deciding code, the engine's loop, the driver, the store,
   the context manager, the compiler, the carriers, the interface, the command and the page) has tests that each build
   a small case and say what holds of it as a whole, what each expects taken from the design tree and the part's own
   documentation, never from its code. This layer is the one to catch a rule built otherwise than the design says,
   and the one where each rule a change builds is first pinned.

   Two tests read the source itself, not what it does (principle nothing-passes-for-normal): no source that is not a
   test takes a missing or failed value for another without saying why beside the code. For Rust it is the test
   `silent` of the crate `repo_rules`, which parses each source with `syn`; for the page it is the test
   `page-sources.test.ts`, which runs the rule of `default-reason.ts` on the syntax tree TypeScript itself gives
   each source (`syntax-tree.ts`). A comment cannot switch off a rule. The Rust guard finds `unwrap_or`, `unwrap_or_default`,
   `unwrap_or_else`, `map_or`, `map_or_else`, any `.ok()` (also written `Option::unwrap_or(..)`,
   `<Option<u8>>::unwrap_or(..)` or `Result::ok`, called or handed on), `let _ =`, `_ =` and the side of an error that
   carries on (an `Err(_)` arm, the `_` arm beside an `Ok(..)` arm, `if let Err(_)`, the `else` of `if let Ok(..)`,
   `while let Ok(..)`, the `else` of `let Ok(..) = .. else`; an `Ok(..)` inside a tuple or `Some(..)` counts as one)
   in the arguments of a macro too. The page guard finds `??`, `??=`, `||` with a literal, a signed number, a template without
   a substitution, an array, an object, a `new` or `void 0` on its right, a `catch` or a `.catch(..)` that does not
   end in a `throw`, and a `.then` given two handlers on the page, in its scripts (`.js`, `.mjs`) as in its
   TypeScript. A place that ends in `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `std::process::exit` or a new
   `Err(..)`, or in a `throw`, refuses the failure and needs nothing; any other place needs a comment `// default:
   <why this value is right>` on its line or in the comment lines that end directly above it, and an empty reason, a
   doc comment or a blank line between does not count. Which sources are tests is read from `[tests].paths` of
   `wf-agents.toml` by each guard, never listed again; a declaration, a file or a source that cannot be read, a source
   that the default check cannot parse, a source with a `cfg` of more than twelve atoms, and no source at all fail the
   guard. Every file and function in scope is checked. The page guard reports the first error from TypeScript's parser
   with its line. The page's `typecheck` and `lint` apply additional grammar checks to the sources each covers. Both
   checks omit `.jsx`, which the guard reads.
   The checks of the guards of the repository (defaults, names, third-party crates,
   test programs and file names) are the non-test code of the crate `repo_rules`, which no test path names, so a change that
   only tests may make cannot change a guard; its `tests.rs` files run each check on the repository and on small
   samples, and the engine's own test `names` gives the guard of names what the engine declares. The silent test,
   `no_source_takes_a_failed_or_missing_value_for_a_default_without_saying_why`, checks the default reasons, and runs
   beside a fast request that names a Rust test. Its
   sibling `every_test_module_is_a_declared_test_path` checks that each test module the crates declare by
   `#[cfg(test)] mod name;` (found by name beside the declaring file; a directory module means every tracked file
   under it) is named `tests.rs` or lies under a `tests/` directory; any other fails it. A test module declared with a
   `#[path]` fails it too, unless its file is a test path by that name, and such a `#[path]` is read from every Rust
   file, test paths included. The modules a test whole declares are test modules too, so the same rules hold for them.
   A source that is a test whole by `#![cfg(..)]` fails it too, wherever a module declares it. A `cfg` counts when it
   holds in a test build and in no other build, read with Rust's meaning of `not`, `all` and `any`: `test`, `any(test)`,
   `not(not(test))` and `all(test, ..)` count, `not(test)` and `any(test, ..)` do not. A predicate that holds in no
   build, such as `all(test, feature = "x", not(feature = "x"))`, does not count either. The guard reads a `cfg` by
   searching over its atoms, `test` counted, and a predicate of more than twelve atoms fails the guard, which names its
   file. The search takes time in two to the power of the atoms: on the test binary, one reading each, the worst shape
   took 0.45 s at thirteen atoms, 0.96 s at fourteen, 2.0 s at fifteen and 4.4 s at sixteen, and seventeen atoms ran
   past 9 s. At the limit the worst shape took 0.216 s at twelve atoms and 0.023 s at eight (run 47456676515; one
   reading each). A doubling estimate had put eight atoms at about 0.014 s; that estimate was too low, since a small
   predicate carries a fixed cost. Cargo's target directories (`examples`, `benches`, `tests` and `src/bin`) count as
   roots only beside a `Cargo.toml`, and `src/lib.rs` and `src/main.rs` are crate roots only where their `src` lies in
   a package. An inline `#[cfg(test)] mod tests { }` does not make its file a test file. A `mod` declared inside a
   test context is a test module too: a test item, a test impl or trait item, or a statement, expression, match arm,
   struct-expression field or enum variant that a test attribute marks. The sibling reads only the sources that a
   text prefilter passes, which holds every source that declares a test module, is a test whole or may call
   `include!`, and each file a test context includes. It reads each from its tokens and parses the top-level items
   that hold the word `mod` or `include` from those same tokens, not from their printed text. A source whose tokens or
   items it cannot read stops the guard, which names its file.
   A `mod` the parser leaves unread, in the tokens of a macro that does not parse as a list of expressions or of a node
   the parser keeps as tokens, fails both guards and names its file: whether that module is a test is not read from
   those tokens. A `cfg` of more than twelve atoms anywhere in a source, in the tokens of a macro too, fails both
   guards. The sibling also reads the tokens of an item the parser keeps as tokens, which the default check does not
   visit, so a file the default check passes can stop the sibling; the stop names the file. A syntax error in an item
   the sibling does not parse is not reported by it; the build reports it in any source a crate compiles.
   Both also stop, naming the file, on a `cfg_attr` that gives a `path`, a `cfg` or another `cfg_attr` (the module's
   file or its test-ness would be under a condition they do not follow; `cfg_attr(test, allow(..))` is read as any
   attribute), on a `mod $name;` of a macro, and on an `include!` whose path is no string literal, but for
   `concat!(env!("OUT_DIR"), ..)`, which names a file outside the repository, or whose file is no Rust source under
   `crates/`. Each `include!` is read from every Rust source of the crates that calls it, test paths included. An
   `include!("file")` brings the file in as rustc does: the modules it declares lie in the included file's directory,
   as a `mod.rs`'s do, whatever its name. Where every `include!` of a file stands in a test context (a test item, a
   source that is a test whole, a source that is a test path by its name, or a file such a context includes), a plain
   `mod x;` of the included file is a test module and must follow the names; a file that a non-test context includes
   too holds code modules. The default check still reads the included file as code, since the build scripts compile
   the same files. The guard of names reads no module declaration: it
   reads the tracked Rust sources under a crate's `src` that the declaration does not name as tests, the list the default
   check reads, and relies on the sibling for the file of each declared test module being one of the files left out.
   Inside a file it marks an item as a test only by a literal `#[cfg(test)]`.
   Each guard has
   tests on small sources: each way to default or to drop a failure found with no reason and passed with one, a reason
   too far, empty or in a doc comment not counting, what refuses passed, and each failure to read stopping the guard.

   A third check reads the page's source in the same test file (principle one-catalogue-of-words): no source of
   `client/src` says the page's own words outside the catalogue, `client/src/words.ts` and `client/src/works/words.ts`.
   Its rule is `words-in-the-catalogue.ts`; it runs in the one walk of the one tree that the guard of defaults
   runs in, so each file is parsed once. It finds the text of a JSX element and any text of a `title`, `aria-label`,
   `placeholder` or `alt` that has a letter, however short, and a string or a template anywhere else that says two or
   more words (a word has two letters or more, so an SVG path is none). It leaves be an import's or an export's source, a
   property's name, the operand of a comparison, a `case`, a directive, a type's literal and the value of `className`,
   `key`, `role`, `type`, `name`, `id`, `kind`, `htmlFor`, `rel`, `target`, `d` and `data-*`; and the text that the
   browser reads and no one does: a list of fonts that ends in a generic family, a value made only of calls of the
   functions CSS defines (`calc(100% + var(--gap))`; a call of another name is a word), a text made only of CSS rules
   (`.line { stroke: red; }`, nothing else round them), and the argument of `querySelector`, `querySelectorAll`,
   `closest`, `matches` and `matchMedia`. It cannot find one word passed on in a variable or an array: that is moved to
   the catalogue by hand. The sources the rule is not run on are `client/src/guard/`, the two catalogue files, the
   made-up data of the console (`mock.ts`, `fake.ts`, `architect.fixtures.ts`, `replies.fixtures.ts`) and the support of
   tests (`harness.tsx`, `no-unstubbed-fetch.ts`), each named in the test with its reason (decision
   the-words-check-reads-the-whole-page-but-the-files-it-leaves-be). A file outside them that says words of the page
   fails the test, whatever view it belongs to.

   The same pass checks that native text inputs, textareas and editable elements use a draft control, including in
   shared parts. It allows the specific Settings fields whose edits their form or field keeps, and secret inputs,
   which keep nothing. Each rule has edge tests and a test on the page's sources. The test file is the page file of the
   nightly group
   `page-sources`: it runs every week and, before a merge, where the change touches `client/` or `wf-agents.toml`; its
   test of defaults also runs beside a fast request that names a page test. The small reader tests in
   `syntax-tree.test.ts` run before every merge.

   Where the engine starts programs is held by the compiler, not by a guard that reads the sources. A start of a
   program costs milliseconds, and a command of git that a repository's configuration can make run a program (a
   file-system monitor, a hook, a signing program) must not run one with the engine's environment, which an agent can
   write the configuration for. So `wf-agents`, the engine and its commands such as `wf-agents install`, makes every
   command of a program by one entry, `crates/carry_base/src/programs.rs`, for a purpose of its list that says why the
   program must be started; the entry gives every git command the settings that stop those programs and an
   environment of only what is kept, whatever the code that asks for it. Clippy refuses the standard library's and
   tokio's `Command::new` anywhere else (`disallowed-methods` of `clippy.toml`), but in tests, which allow it at their
   crate's root. A test builds a command of each purpose of git and finds the settings and the cleared environment,
   and the tests of `crates/carry/src/git/tests/starts.rs` count each operation's starts by purpose. The compiler
   does not see a program a purpose takes by the name the installation gives (`gh`, `curl`, the agents' program) that
   is git under another name, nor git named inside the text a shell runs (`sh -c "git status"`): the shells the engine
   starts run the project's declared commands, which are the project's own.

4. **One case, one test.** Each part that keeps state over time (the deciding code, the loop, the driver, the store
   and the context manager) is kept right by tests that each build one case and check what the code does in it. The
   hard cases are written out among them: an engine stopped between two steps or at every call of the store, a write
   while a round is under way, a return after a send-back. A fault found any other way is added as a test of the case
   that shows it. No test draws histories at random or searches every path within a bound: such tests were held to
   their records, what they had caught is held by direct tests, and they took more time than all the other tests
   together (`docs/fast-checks.md`, principle 10). What is given up is a fault that only an order of events nobody
   wrote a test for would show.

   A comparison that fails says only where the two sides first differ: the crate `test_support` gives `assert_eq!`
   and `assert_ne!` under the standard library's names, each crate takes them in at its root with `#[macro_use] extern
   crate test_support;`, and `clippy.toml` forbids the standard library's, so a root without the line fails the lint.
   A message that prints a whole value another way goes through `test_support::short`.

   A test that needs the repository's deliver flow, or the flow of the homes the items of a test stand under, takes it
   from the crate `repo_flows`, which reads and compiles `flow/deliver` once for a process and gives the home flow as a
   copy of it under another name with its items at a root; a test of the crate holds that copy equal to compiling the
   files under that name (decision tests-take-the-repositorys-deliver-flow-compiled-once-from-one-crate).

   A test that needs what is written beside the flows (`flow/agents/`) takes it from the same crate, which reads it once
   for a process and gives a copy. A read shapes every file there and grows with them, and was the largest start of
   many tests, so a test reads no more than it uses: of the pull-request, questions and cost files, which many tests
   use alone, it calls the reader `flow::agents` gives for that file (`pull_request`, `asks`, `cost`), which makes the
   checks the whole read makes of it.

5. **The flows as the repository defines them.** The flow's routing is kept right by tests in the suite, which run at
   every change, not by trying the flow once; a cell's words are tried apart (10), not its routing. A trial goes
   one way through the flow; the next change then meets a way no one ever ran.

   Each flow the repository defines is compiled with the files beside the flows, and the system prompt of each of its
   lines and the form of its return are made and checked. `wf-agents flow situations` writes the situations an entry
   of each cell was found in by a search of the context crate: works of the flow taken through the engine's own loop
   with the context manager entering each round, by an action set of its own, seeded and bounded. For each situation it
   keeps a script that carries such a round out on a fresh work, so that each situation is a round a work reached and
   no rule of what a cell can be entered in is kept in step by hand (decision
   the-situations-tool-writes-the-situations-a-search-reached). With `--first` it writes only the situation each cell
   was first entered in, from a search that ends once each cell was entered, and says how many words and characters the
   system prompt and the first message are; a cell with no first entry fails the command, naming it. Without `--first`,
   run it from an optimized build: the search takes up to two minutes there, and many times that in a debug build. The search's own
   tests run scripts on the small flow of the context crate's tests: a script run again enters the same rounds in the
   same situations, alone or beside others. A fault of a flow's routing, wherever it was seen, is written as a test of the case that shows
   it (4).

6. **The edge with the outside.** The carriers are run against what the engine does not control: git, in a
   repository made for each test; a stand-in for the agents' command line that keeps what it was given and prints a
   return in its form; a second agents' program of the tests' own, unlike Claude Code's in every way the interface of
   `crates/program` lets a program be, so that a path that goes around the interface fails; what that command line
   really printed, kept as it printed it; and the project's workflow
   files, as the engine relies on them. This layer is the one to catch a wrong belief about an outside program: the
   form of its output, what git does, a workflow's jobs and results. Such a fault gets a test with the program itself
   where CI can run it, and otherwise with what the program really printed, never with an imitation written from the
   belief that was wrong. The real git tests run on the runner image's git, which follows git's latest release, and the
   job `oldest-git` of the full workflow, which a fast request may name, runs those of `carry` and `carry_base` again on
   the minimum git that `docs/installing.md` names, but those of the reftable format, which that git does not have.
   To read a change under `flow/` whole, a fast request names the check `flow-texts`, which writes the text each cell of
   each flow is sent, with the program of the commit, into the artifact `flow-texts`.

7. **The program whole.** The command runs as a command over a data directory of its own, its agents, acts and tools
   following a script, and the interface's routes are asked as the page asks them, over the engine's loop. This layer
   is the one to catch parts each right alone and joined wrong: a command that prints past its bound (principle
   a-look-brings-back-little), a route that gives the page other than what it reads, two flows handing a work between
   them.

8. **The page.** Its tests run in Node for what it works out from the data, in a stand-in for the browser for what a
   view draws from it, and in a real browser for what only a browser does: drawing, layout, the pointer, the keys and
   motion. A fault that shows only in a browser gets its test in a browser (principle
   a-defect-is-seen-before-it-is-fixed), which runs in CI, as no tool an agent has opens one (principle
   no-tool-opens-a-browser). A browser test of the page waits on a condition with `expect.poll`, never for a fixed time,
   and the bound of that wait and a test's own limit are set once, in the browser project of `client/vite.config.ts`:
   the machine that runs the tests runs other work too, so what a test waits for takes longer at times. The browser
   project runs its files one at a time (`fileParallelism: false`: it costs the stage about 3 % of its time and ends the
   files' fight for the processor and for the one shared `localStorage`; the measurement is in
   research/browser-files-in-turn-measured.md), and a test that reads a pixel of a scene that animates stops the
   scene's own clock first, so that two reads see one picture. The browser project pre-bundles the flowchart's two ELK
   imports. If Vite discovers them during collection, it can reload a module while Vitest is registering a suite and
   leave that module without a runner. The [Chromium trials](../research/browser-test-import.md) show the failure.
   Every test in Node and in the stand-in is run with a `fetch` that refuses a request the test did not stub and fails it,
   naming the address (`client/src/no-unstubbed-fetch.ts`, in the unit project's `setupFiles`); a test that needs an
   answer stubs `fetch` itself.
   One test in Node reads every stylesheet of the page and fails on a raw colour, size or space in any but `tokens.css`
   (principle no-raw-values-in-styles); a value that cannot be a named one is listed in that test with its reason.
   The page's tests of the flowchart read a copy of the engineer flow as the route gives it
   (`client/src/graph/engineer-flow.json`). A work that changes the flow's words writes the copy with `wf-agents flow
   definition flow/engineer client/src/graph/engineer-flow.json`; a test in `crates/web` holds the copy to the route's
   answer and, where they differ, says that command and only the lines to change, for the case where the installed
   program is older than the work's code and writes the old text (decision
   the-pages-copy-of-the-engineer-flow-is-written-by-a-command).

9. A test that fails and then passes on the same commit is a fault of the test or of the code, never noise: it is
   kept as an observation that becomes an item (decision a-red-the-change-did-not-make-is-not-sent-back). The repair
   makes the test wait for what it needs, an event the code under test makes that the test can see, and never for a
   time that stands for it. A test waits for no real time either: where the code under test waits, for a limit, a
   retry or a window in which something must not happen, the test moves a clock it holds (the loop's, or tokio's
   stopped clock) or ticks a stand-in, so that the case costs no seconds and a slow machine changes nothing
   (`docs/fast-checks.md`, principle 10). In the `host::github` tests no upper bound on elapsed time is
   below 30 s, since such a bound measures the machine; two events that must come together are compared by the stamps
   the fake GitHub gives each of them.

## Each cell's words

10. A cell knows only its data (principle a-cell-knows-only-its-data). Which cell runs, and what it is given, in every
    situation is kept right by the suite (4, 5); how a model reads the words is not. It is tested on what real works
    bring: a round that went wrong in a trial is traced and mended in forks of its session (27), and the mended words
    are tried on the next real works. No cases are made for a cell, nor a project for them: on the made project of the
    first cases, 42 failed on faults of the made data rather than of the words, and its made CI passed a test that
    could only panic.

## Rare cases, brought about on purpose

11. A rare case, such as a failure of each kind, a usage limit and its reset, an answer that takes another option, a
    limit reached, the owner acting while a round is under way, the engine stopped between two steps, or a session
    lost or compacted, seldom comes in a real run, and when it comes it comes in a work that matters. The suite
    builds each such case on purpose (4); a script brings one about too, with the real program, its store and its
    page, so that it can be looked at as well.

12. **A script in place of the agents.** The program runs with a script, and every agent, act of the engine and tool
    does what the script says, round by round, at no cost of a model. A round's return depends only on its flow, cell,
    run and round and the versions its run started from, so that a run stopped and started again goes on as it would
    have. Such a run shows what the engine and the page do with the case.

13. **What a script says**, for one case: what each round of each cell returns (what it hands in, asks or fails with,
    and what it takes); what each tool answers; what people and the outside do, each at a state of the work, such as
    an answer while the work waits for it, a pause while a round is under way, or the engine stopped at a step; and
    the path the run must take: the cells in their order, each wait and whom it waits for, and how the work ends.

14. **How its run is judged.** A program reads the run's records against the path its script states, and names the
    first step that left it, with what the records hold there. A script kept beside the flows whose agents are all
    stood in for is run by a test of the suite, so that a change of the flow it no longer fits fails at that change,
    not when someone next runs it. A rare case met in a real run that no script reaches becomes a script, and a fault it
    showed gets its test at its layer (2).

15. Not built: a script's acts of people and the outside, and its path; the program that judges a run by it; and the
    suite running the scripts kept beside the flows.

## Every state of the page

16. The owner judges every element of the page in each state it can show (Article 8), and a real run reaches most of
    those states seldom or never. So each is brought about on a test installation: a store of made-up items, apart from
    the real installation, served on a port of its own by the program of the change being judged, where every round
    follows a script.

17. Only the program writes the store. A build starts the engine on an empty data directory (`--new`) with a script,
    adds the items, and brings each work to its state with the engine's own commands and its interface, each act at the
    state it waits for. A state written into the store by hand may be one no engine reaches, and the page would be
    judged on it.

18. The states are taken from the flow's definition and the engine's own kinds, never from what was seen: under way at
    each cell; waiting, at each cell that can, for each thing it can wait for (an answer, a call's result, the engine's
    own question, an item it depends on); at each limit; on hold, by its own hold and by the holds of the items that
    depend on it; outside the running scope; paused by the engine for each kind of failure; stalled; merged by each way
    through the flow, merged outside the engine, and cancelled at each point; never begun; and the installation's own
    states, such as the wait for a service and every
    slot taken. A change that adds a state the page can show adds it to the build in the same work.

19. The build checks that each work reached its state, and writes the list of the states, each with the item that
    shows it, and each it could not bring about with why (principle nothing-passes-for-normal). The owner goes down the
    list on the test page in a browser, opening each state by its item. Each start serves a fresh copy of the store, so
    that what the owner does there is gone at the next, and a round left under way lasts hours, so that it stays under
    way.

20. The page's own made-up data, which it can show in place of the engine's, are for designing a view before the engine
    gives what it shows. They agree with themselves and not with the engine, so no change of the page is approved on
    them.

21. Not built: the script saying all the build needs (what a round does in one work alone, the questions a return asks
    as data, the engine's own questions, the context a round ends with, a tool's time in one work), so that the build
    runs the program as it is rather than one changed for it; the build kept in the repository beside the program it
    drives, as 25 needs, the items it fills the store with given from the installation's data (principle
    each-setting-where-it-is-true); and the states a script cannot bring about: sessions kept warm and what a round
    wrote to the cache, which only a trial shows (22); the settings and the levels, which a script runs without; the
    copies of the store; and times spread as a real installation's are, which needs the build to run on a clock of its
    own (principle outside-behind-interfaces).

## A trial on the real installation

22. A trial runs real works of the project on the real installation, for what no test, no case and no script shows:
    the cells of a work together, in the sessions their lines share and those sessions' cache; the host; what works
    cost; and the cells' words on what real works bring. Its works are real items that
    need doing; a made-up item belongs on the test installation (16), never on the real one.

### Before it

23. What is tried is merged first, and the installation runs a commit of main, so that what runs has passed the whole
    suite. For each change that goes in, an agent that did not make it lists every behaviour the change makes, each with
    the test that guards it, since the one that made it lists what it meant to do; a behaviour no test guards gets one
    before the trial, or, where only a model's reading shows it, is looked for in the trial. Beside each behaviour
    stands what in a real run would show it, which the trial looks for.

24. Before it is installed, a cell whose words changed has been through what principle
    change-cells-on-what-their-forks-bear-out asks (27): the work that changes them asks the forks itself, by the tool
    `fork`, of a past round that went wrong, and writes each answer into its evidence, which the test review checks
    against `fork_runs`.

25. A trial begins with one work and every other paused, and works go side by side only once the rounds of one show
    nothing new: a fault met by several works at once is paid for in each (Article 3).

### While it runs

26. A changed flow is tried one round at a time: before the next round runs, its inputs are read (their order, their
    size, and nothing given that the session already held), its return and route, and its token and cache numbers;
    then a fork asks about the cell's text (27). A hundred and one rounds run in a row once missed a problem that was
    there in the first; a round's numbers show an input given twice or a cache missed, which its return does not. Every
    trial goes so: the item is taken off hold and put on hold again as soon as its round has begun, so that the round
    ends and the next one waits.

27. What an agent thinks of a cell is asked after its round, in a fork of its session, nothing of the work changed:
    `wf-agents fork` asks it through the engine, on the command line of the session's last round, every use of a tool
    refused; the round itself runs as usual, and the agent is not told it is being tested. The fork is asked only about
    the cell's text: which words can be read another way, what is missing or unneeded, how to fix each, quoting the
    text. An agent that knows it is being tested does not do what it would in real work (an inference, not measured).
    The return cannot show which words can be read another way; the fork, holding everything the round saw, can. Asking
    why it acted as it did is refused whole by the model's safety check (it happened on 2026-11-08). Claude receives
    an opening message shared by all forks of the round so they can use the same prompt cache, then receives the
    question. Codex receives the question alone. A fork's spend covers all its messages and is kept with the
    work whose round is forked; where another work asks for the fork, that work pays it: it counts in that work's spend
    and budget, not in the forked work's. Before paying, `preview` on the tool, or `wf-agents fork --preview`, says
    without calling a model whether the round can be forked, what its session held, whether the cache still holds it,
    what a fork may cost and the blocks its answer may go into. A fork names the text block for its answer with `--into` and writes there, including its reason if it has
    nothing to point out.
    To see what a round's agent does on the message it was given, or on that message with a block at another version,
    the tool's `resend` has the engine send the kept message again, alone, to a fork begun at the end of the last
    round before it that reached its session, run with the model and effort the round ran with. The asker is not given the message; it
    is given the fork's whole return, with no block to name. It cannot be asked of a session's first round, nor of a
    program that forks only at the session's end.
    A fork keeps its session's program, model and form of return, whether it is asked a question or sent a message
    again. So it shows how words read and what the agent would choose or do, not that it fills a changed form of return
    right the first time: only a real round of a session begun after the change is installed shows that.
    A cell of the engineer flow or of the study flow asks the same by the tool `fork`, of any work, one that goes on, as
    the architect's work does, as well as one that has ended: a fork of a work that has not ended begins at the round's
    last message, reads nothing a round or a ping writes after it, and so holds nothing of its session's line, while the
    forks of one line run one after another so that forks with a shared opening can reuse its cache. Where a
    fork can begin only at the session's end, it holds the line, and is refused while a round or a ping of the line is
    under way. A round that has not ended is not forked, and the round asked where none is named is the run's last that
    ended. A session the program compacted after the round is forked at the round all the same, for the program keeps
    the session's messages and sends a fork the session as it stood there; one the program lost is not. What a fork was
    measured to hold is told with its result, each where it holds and with no cause: that the program compacted the
    session before the fork's first call, and that its first request held under half
    of what the round ended with; its first request's share read from the cache is told with how long the cache had
    expired. The engine keeps each call and what it gave as the datum `fork_runs` where the flow has one, which the test
    review reads beside what the change's evidence says of it. If the tool has no answer to hand back, it says whether
    the program could start, how far it got, and what the stream reports about model calls for the question. When it
    reports no call, whether the model received the question is still unknown. The fork keeps usage from completed
    messages and known calls in unfinished messages, using the same rule at the end of a fork and on recovery. It
    prices missing costs from the eligible reports available when the engine records the fork's first start, including
    on account retries. The driver updates compensated sums for each program and model and fits only the models a
    stream needs. Near a rounding or fit boundary the sums can change a new estimate's amount or availability. The
    fork marks the cost unknown when neither the stream nor the estimate supplies it. On restart the driver
    reconstructs the view at each outstanding start, and the carrier stops reading files at the next outstanding
    start of the same round. The tool gives the error
    it can identify, including an opening message's failure when the question has no result. For a program that can
    fork only at the session's end, the engine refuses where it recorded a later attempt for that session. The tool
    names the requested run and round, the later attempt's existence and the program's limit. The attempt record
    alone leaves message delivery unknown. The flow version at the round's start supplies its line and read-only rule.
    The first later try of that session and any intervening successful ping give the cache reference. A fork needs the
    original session ID, generated by the engine or reported by the program. The request takes the necessary records
    from the driver's tally as it is asked.

    An engineer can set `read_tree` on a fork tool request to try a new reading task on the recorded design tree.
    Both works must have the same recorded project. The fork's program receives a private working directory and can
    ask the engine for a file range or a directory listing through its structured return. The engine names the next
    line when it cuts a reply. If a batch has too little room for a file's first requested line, the reply names the
    path and line to request in a smaller batch. The engine keeps which recorded attempt supplied the tree and, for
    each start, which ranges it wrote, which were acknowledged and whether the next model call was reported. The
    queryable reading record holds the approved paths and these facts. An acknowledgement proves receipt by the
    program. Whether the agent used or understood the text is judged separately from its final answer.

    Before each start of such a fork the engine rehearses it: the installed program is run as the fork will be, on a
    copy of the recorded session cut where the fork begins, against a stand-in for the model's service on the machine,
    with a made-up token. The fork starts only where every call of the model held the session's history and only the
    return tool, no request of any kind held a file planted for it or the message put after the cut, and every request
    could be searched; it is held to the version the rehearsal reported. The rehearsal sees only the ways it sets traps
    for: files named with `@` and a session not cut where the fork begins were each shown to fire by a control; it does not see what else the engine's own program directory or a
    real account's service switches add. It reads the program's session file, whose format the program does not
    document, so a release that changes only that format stops isolated reading until the code follows
    (`research/fork-design-reads.md`).

    Before merge, check the exchange with known Git objects and controlled program responses, including an interruption
    between a saved answer and its delivery. After installation, repeat the original trial from W722 run 2 round 1
    in the same project with the revised task and without a supplied file list or text. Compare the agent's choices,
    requested and confirmed ranges, continuation and final answer with the recorded tree, and check the saved spend.
    The command line reads at most twenty later rounds left out from that snapshot at a time. It says how many remain
    and gives the command that reads the next page. The tool's reply needs no list. The tool says when the cause is
    unknown and distinguishes a plain reply
    and a missing, blank or invalid block. A return that contains both an outcome and a tool request gives no answer.
    The tool uses fixed messages for these facts. What a model reads of the tool's words and of the sentence that names
    the block can be tried only on a fork of a past round once the words are installed, since the engine runs a commit of
    main.

    Where an agent did what its cell did not mean, the words are traced before they change. Each guess at which
    words led it there is written down first, with those words. A fork of its session, from the end of the round it
    went wrong in, is asked of each guess what those words told it and which sentence it went by, quoting it, the
    guess itself not told; and once more, what else it was given bore on it. Only a guess its answers bear out leads
    to a change. A fork from the same moment is then given the changed words and asked the same questions, and the
    words change again until it reads them as the cell means. Only then is the round given to a fork from the same
    moment as it would now read it, and it writes what it would hand in: the change stands where that does what the
    cell means. In work 11, of three guesses at why an answer to the owner was put off for three
    rounds, the fork bore out two and showed the third wrong, which would have changed words that were not at fault.

28. What is read of each round is read where it shows: its inputs on the round's panel, as they were sent, and in its
    line's system prompt, against what its cell names and the order the flow declares (principle cache-order); its
    return, what was sent back and why, and the engine's reason for what runs next, on the work's page; what its agent
    reported in `observations`, in the Observations view; its numbers on the same panel, and each against the line of
    its own history (principle judged-by-own-history) in the data the page is given, with what went past those lines in
    the System data and in `wf-agents system`, none of it drawn on the page; and in the engine's log, what the engine
    met outside any work. The assistant reads the same through the commands that show a work (principle
    a-look-brings-back-little).

29. Every return sent back, and every way round between the same two cells after the first, is a finding (principles
    converging-fixes and report-all-at-once). Each finding is recorded at once, as an observation or an item. A fault of
    the engine or of the page holds the trial: the work stays paused until the fix is installed, and goes on from its
    records, not from its start (principle keep-what-was-paid-for). A cell's words change only as 24 says.

### After it

30. Each behaviour listed before is said as seen, with the round it showed in, by its work, run and round, or as not
    seen, with why; one not seen is brought about by a script (13), or stays said as unseen.

31. The trial's costs, by cell and in all, are set against the history of the flow's works. Once a work ends, each of
    its lines' sessions is forked, as 27 says, and asked about the rules it worked under.

32. Not built: a round's panel showing first what was new to it (document `the-owners-page`, 2); and walking a changed
    flow without acting (document `changed-flow-walks-the-records`, 3).
