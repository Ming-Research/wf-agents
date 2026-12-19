# How much a page test's time depends on the tests that run before it in its file, read on 2026-12-19

Whom it serves: the decision `a-named-page-test-runs-after-the-tests-before-it-in-its-file`, whose reasons it records,
and whoever next changes how a named page test is run or how the check before a merge judges a new test's time. It is
kept while that decision stands.

## What was measured

One page test, the last of `client/src/system/settings/RunningSection.dom.test.tsx` (15 tests, in one file, so in one
Vitest process): "the Settings view's Running section: the spending > reads the figures again as the settings are read
again". It was run by the fast workflow on the hosted runner (`ci.fast.runners = ["github"]`) on commit
`cfc23bfda1171fa096a0422f9dd7e2602e2dfb7f`, named to `run_tests` in four ways. The time is the `time` of its test case
in the run's JUnit file, read by the engine, in milliseconds.

| What was named | Runs | The test | The test before it, or the first test of the file |
| --- | --- | --- | --- |
| the test alone | 50468556772, 50468559561, 50468562367 | 222, 358, 219 | |
| it and the test just before it | 50468564857, 50468568229, 50468570991 | 143, 209, 151 | before it: 240, 334, 264 |
| every test of the file | 50468573531, 50468576103 | 72, 72 | first test: 231, 320 |

## What was found

- Run alone, the test reads 219 to 358 ms; run in its place in the file it reads 72 ms both times. It is over the 200 ms
  limit when it is the first test of the process and well under it in file order.
- One test before it takes most of the extra: 143 to 209 ms. The other 13 tests of the file take the rest: 72 ms is read
  only with all of them before it.
- The first test of the file reads 231 and 320 ms in the whole-file runs while its neighbours read 30 to 140 ms: the
  first render of the file is charged to whichever test runs first.
- Three readings of each way are too few to say how far a reading swings. The way the file is run moves the reading by
  more than 100 ms and the swing within a way by about 70 ms (219 to 358 ms alone).

## After the tool runs a named test in its place

The same test named alone to `run_tests` on commit `83b878a8d06d7a757684ff90c7d380fd9cb06def`, where `ci/fast_page_tests.py`
runs the tests before it in its file too, three times on the hosted runner: 76, 54 and 81 ms (runs 50474100908,
50474103317 and 50474105308), against 222, 358 and 219 ms alone before, and 72 ms in the whole-file runs.

## Selecting by `file:line` instead of by name, and why the tool does not

The question: Vitest 4.1.12 (the version of `client/package.json`) takes `file:line` filters. Could the tool select the
tests to run by them, in place of `--testNamePattern`? What follows is read from Vitest's own source at the tag
`v4.1.12` (`packages/runner/src/utils/collect.ts` and `packages/runner/src/suite.ts`) and from its documentation of
filtering, on 2026-12-19. Vitest was not run with a line filter: the worktree has no `node_modules`, and `run_tests` runs
Vitest only through a named test.

- Several lines of one file go in one run. The documentation gives `basic/foo.test.ts:10 basic/foo.test.ts:25`, and
  says ranges are not supported.
- A test runs where its `location.line` is exactly one of the lines. A suite whose line is given runs all its tests. Every
  other test is skipped, and a line that no test or suite has makes a file error, "No test found in FILE in line(s) N".
- `location` is set only where `includeTaskLocation` is on, and the source says that where it is off every test is
  skipped. Whether a line filter on the command line turns it on was not looked up.
- The line is the line that the stack trace of the `it` call gives for the frame in the test file, taken when the test is
  made. Every test made by one call, a `.each` table, a loop or a template, has the one line.

The tool keeps the name pattern, for three reasons:

1. The line the tool knows (`Test.line`) is the line where the call starts in the source text. Vitest's is the line
   its stack trace gives. That the two are the same for a call written over several lines, for `it.each(rows)(title,
   body)` and for a test made inside a helper function was not tried, and a wrong line costs a file error or a named
   test that did not run.
2. Lines would not select exactly the tests wanted either: the instances of one table or loop share a line, so those
   after the named one run, as they do with the pattern.
3. A test is named by its titles in every request and in the results, so a selection by name needs nothing more than the
   name. The one thing lines would remove is a pattern's match of the same titles in another file of the same run, and a
   name that two files hold is already ambiguous to the engine, which keeps a test by its unit and its name.
