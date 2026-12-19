# Whether a render before a page test file's tests takes the first test's extra time off it, read on 2026-12-19

Whom it serves: whoever decides how the first test of a page test file is judged by the limit for one test (the decision
`a-new-test-over-the-line-in-three-readings-fails-the-merge-check`). It is kept while a page test file has no warm-up of
its page before its tests.

## The question

The first test of a page test file reads far more than its neighbours: in `research/page-test-position-measured.md`, the
first test of `client/src/system/settings/RunningSection.dom.test.tsx` read 231 and 320 ms where its neighbours read 30
to 140 ms. The cost is the file's: the first render in a fresh test process, charged to whichever test runs first. Does a
small React render and unmount in happy-dom, made once as a file that draws in a DOM is loaded (in `client/src/dom-setup.ts`,
which such a file imports first), before any of its tests, take that cost off the first test?

## The comparison

Two commits that differ only in that render: the work's commit and the same commit with the render added to
`client/src/dom-setup.ts`. On each, the fast workflow on the hosted runner (`ci.fast.runners = ["github"]`) runs every
test of one file, named to `run_tests`: three runs of `RunningSection.dom.test.tsx` (15 tests) and three of
`client/src/system/settings/Dock.dom.test.tsx` (10 tests), each file alone in its request, all twelve requests asked
together. The time is the `time` of each test case in the run's JUnit file, read by the engine.

The first test's extra time in a run is its time less the median of the other tests of its file in the same run.

## The criterion, set before measuring

The render is taken up where, in both files, the median of the first test's extra time over the three runs with the
render is at most half of that over the three runs without it, and the first test reads under 200 ms in each run with
the render. Otherwise it is not: the extra time is then the cost of the file's own code run the first time, which no
render that every file shares can take off.

## A second comparison, set after the first was measured and before the second was

Where the first render that every file shares does not take the cost off, a render of the file's own view may: a
`beforeAll` at the top of `RunningSection.dom.test.tsx` that draws the Settings view over the file's usual source, waits
for it to settle and takes it down (`draw`, `settle` and `cleanUp` of `client/src/system/settings/harness.tsx`), on the
work's commit without the render in `dom-setup.ts`. Three runs of every test of the file, as above, judged by the same
criterion against the three runs of the file without it. It also shows whether Vitest charges the time of a `beforeAll`
to the first test: where it does, the first test reads more, not less.

## What was measured

The commits: without a render, `b65266d7a4d61e52cc5318adb10ca6521a30fdf6`; with the render in `dom-setup.ts`,
`759e9fd5cd4c8fc48802df9b229a98a93f91b3c4`; with the `beforeAll` in `RunningSection.dom.test.tsx`,
`b2a371d70cf27b40b313ae7bb4d3183d57b8d30e`. The two experiment commits were made only to be measured and are on no branch.
Times in milliseconds; "extra" is the first test less the median of the file's other tests in the same run.

| File | Way | Runs | First test | Median of the others | Extra | Second test |
| --- | --- | --- | --- | --- | --- | --- |
| RunningSection | no render | 50470131703, 50470135015, 50470137415 | 318, 253, 262 | 82.5, 82, 82.5 | 235.5, 171, 179.5 | 157, 156, 155 |
| RunningSection | render in `dom-setup.ts` | 50470140110, 50470142599, 50470145031 | 230, 305, 233 | 79, 95.5, 80 | 151, 209.5, 153 | 151, 199, 158 |
| RunningSection | `beforeAll` draw of the view | 50470754967, 50470757465, 50470760229 | 232, 154, 266 | 96.5, 62, 90 | 135.5, 92, 176 | 166, 124, 173 |
| Dock | no render | 50470147785, 50470150273, 50470152726 | 263, 380, 265 | 81, 122, 76 | 182, 258, 189 | 167, 221, 185 |
| Dock | render in `dom-setup.ts` | 50470155523, 50470158176, 50470160729 | 323, 200, 285 | 107, 63, 89 | 216, 137, 196 | 239, 163, 217 |

## What was found

- The render in `dom-setup.ts` is not taken up: the median extra is 153 against 179.5 ms in RunningSection (0.85 of it)
  and 196 against 189 ms in Dock, and the first test read over 200 ms in five of the six runs with it.
- The `beforeAll` draw of the file's own view is not taken up either: the median extra is 135.5 against 179.5 ms (0.75
  of it), and the first test read over 200 ms in two of three runs.
- The second test of each file reads about twice the median of the others in every way (124 to 239 ms): the cost is
  spread over the first two or three tests of the file, and one render before them, of any view, takes little of it.
  This agrees with `research/page-test-position-measured.md`, where one test before the measured one took most of its
  extra time but not all of it.
- The first test did not read more with the `beforeAll` than without it, so Vitest does not appear to charge the time of
  a `beforeAll` to the first test (an inference from three runs, not a reading of Vitest's code).
- Three runs of each way are few: the conclusion is only that neither render takes the cost off by the criterion set,
  not how much each takes.

## What main found afterwards with a fuller warm-up

The Settings page tests were changed on main after this was measured (`research/settings-ceiling-tests-measured.md`, the
section "The first test of a file"): a `beforeAll` that draws the page of the file, types in its first box, presses its
first button and takes it down (`pageOfThisFile` in `client/src/system/settings/harness.tsx` does it twice) read the first
tests of five files at 117, 110, 115, 90 and 88 ms against 290, 313, 294, 264 and 246 ms without it (two runs,
exploratory). So the conclusion above holds for the ways tried here, one render in `dom-setup.ts` and one draw of the view
before the tests, and not for a warm-up that also types and presses. What the two ways differ in was not isolated: the
typed value and the press, the second draw, and the cut page the tests draw on main are each a candidate. A page test
file that has no such warm-up still has a first test that carries the cost of its file.
