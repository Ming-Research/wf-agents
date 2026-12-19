# Why the Settings view's ceiling tests took over 0.2 s, and what a smaller page costs

Whom it serves: whoever writes or changes a test of the Settings view that draws `SettingsView` whole, and the review of
a test's time (`docs/testing.md`, item 1). It is kept until the Settings view or the harness of its tests change enough
to measure again.

Each claim says how it is known: (read) from the code or the records, (measured) by the runs below.

## What was seen

Three tests of the ceilings took 0.15 to 0.54 s in the fast and full workflows, over the 0.2 s a test new to the project
may take, and every run passed (read, the engine's records of works 1431 and 1493, the table `timed_tests`):

| test | readings | range (ms) |
| --- | --- | --- |
| `AccountsSection.dom.test.tsx`: lists a ceiling typed in the bar … | 12 | 319 to 535 |
| `AccountsSection.dom.test.tsx`: saves the ceilings with the keys of the file … | 9 | 153 to 337 |
| `settings.browser.test.tsx`: sets, edits, and clears a weekly usage ceiling … (now `sets a weekly usage ceiling …`) | 12 | 245 to 451 |

## What took the time

The three tests draw the whole `SettingsView` (five sections, every project's tables: 744 nodes in happy-dom, 135 boxes
with a label) to look at one table row and the bar at the foot (read). Two probes of the steps, run by the fast workflow
on temporary commits (runs 50441750922 and 50441911744), found (measured):

- In one process the same steps cost far more the first time than later: the draw and its first settle took 192 ms,
  then 84 ms, then 84 ms; typing into the ceiling's box 39, 14, 10 ms. The tests run early in a file's process, so each
  pays the first-time cost.
- A page with no projects and only the table `owner` (316 nodes), drawn and driven through the steps of the first test,
  took 13+16 ms (draw and settle, then the rest) in the first round against 135+141 ms for the whole page, and 9 to 12
  ms against 19 to 65 ms for the draw in later rounds, the rest 13 to 25 ms against 28 to 85 ms.
- In Chromium, the draw and three saves of the browser test took 10+26 ms for that page against 71+115 ms for the whole
  page the first time, and 8+26 against 20+44 ms later.

## What the change did

The two happy-dom tests draw `fixtureSettingsOfAccounts()` (no project, the `owner` table alone), and the browser test
draws it too and takes one ceiling through the layout and style checks, the other cycles being held by the happy-dom test
`lists a ceiling typed in the bar …` (measured, fast workflow, commit `daa2f67a8`, runs 50443151606, 50443154043,
50443156870, 50443273350 and 50443275569). A test named alone is the first in its process, so it pays the first-time cost
the probes showed; named after the tests that precede it in its file, as the whole suite runs it, it does not:

| test | before (ms) | named alone, first in its process (ms) | in file order (ms, two runs) |
| --- | --- | --- | --- |
| lists a ceiling typed in the bar … | 319 to 535 | 214, 191 | 114, 114 |
| saves the ceilings with the keys of the file … | 153 to 337 | 203, 168 | 94, 98 |
| sets a weekly usage ceiling … (browser, `sets, edits, and clears …` before) | 245 to 451 | 125, 129, 117 | 105, 125 |

The browser test on the trimmed page with its three cycles still took 207 to 273 ms in the fast runs (commits `495b758f0`
and `1069ff4d2`), so it was narrowed to one cycle. The steps of that test, probed on the trimmed page, were each save 21
to 23 ms and each typing 10 to 14 ms in Chromium; the two cycles and the second save taken out cost about 100 ms.

## The other tests of the Settings view

The three ceiling tests were not the only ones near the limit. Of the 134 happy-dom tests of the view, 26 averaged 200 ms
or more, 14 averaged 150 to 200 ms, and 35 read 200 ms or more at least once in the works from 1499 on (read, the engine's
records, the tables `timed_tests` and `tests_ever_reported`). The test that sets a project's slots to 0 read 0.115 s among
the tests of its file and 0.241 s named alone (measured, fast workflow on main's head, runs 50467295587 and 50467297639).

### What a page of the view costs in nodes

The whole fixture draws 728 nodes; the frame alone (the accounts, the look, the bar) 257, 213 with one account and 184 with
none; the Others section with its programs 494 (measured, probes in the fast workflow, runs 50468372939 and 50469362260,
the nodes of each page after it is read). The time of a draw and of each press and typed value goes with the nodes drawn
(measured by W1497, above), so each test file now cuts the page its tests draw to the keys they look at
(`pageOfThisFile`, `settingsSource(page, cut)`), and the harness fails a test that draws more than 600 nodes unless
it says it needs the whole page. The largest cut a test draws is 564 nodes (a Projects test that adds rows).

### What the cuts did

The same 142 tests, in one fast request each, on the same runner kind (measured; a request runs its files side by side):

| commit | request | median (ms) | over 150 ms | over 200 ms |
| --- | --- | --- | --- | --- |
| `0e7409ebf`, tests cut, the Others tests not yet narrowed | run 50468955355 (132 passed, 10 failed for what the cuts left out) | 104 | 38 | 24 |
| `62ab94c5d`, the failures mended | run 50469364792 (142 passed) | 73 | 18 | 6 |

The first test of the Running file read 0.324 s, 0.225 s and 0.290 s in three runs of the same cut (runs 50468955355,
50469364792 and 50469623226), so one reading says little of a test and the readings of several runs say more.

### The first test of a file

With the pages cut, the first test of each file still read 0.19 to 0.31 s (Running 0.290, the bar 0.313, Others 0.294,
Projects 0.264, Look 0.246 s in run 50469623226, commit `ca4e2d609`, 62 tests of five files), and 23 of the 62 read over
0.15 s. The same tests with one more thing, a draw of the file's cut page before the first test (a `beforeAll` that draws
the page, types in its first box, presses its first button and takes it down), read as follows (run 50469625612, an
unattached commit on top of `ca4e2d609`):

| | median (ms) | over 150 ms | over 200 ms | first test of Running, bar, Others, Projects, Look (ms) |
| --- | --- | --- | --- | --- |
| cut pages | 128 | 23 | 9 | 290, 313, 294, 264, 246 |
| cut pages and the draw before the file | 70 | 2 | 1 | 117, 110, 115, 90, 88 |

The job took 46 s and 41 s. Two runs, one reading of each test; the question was asked before the second run and no
rejection criterion was set before it, so it is exploratory.

### Where the time of a test goes

A probe test (not kept) timed the steps of a test on the Projects cut, 463 nodes, in two runs of the fast workflow (runs
50473000755 and 50473002838; each step the mean of its repeats, in ms, the two runs side by side):

| step | run 1 | run 2 |
| --- | --- | --- |
| `draw` | 1.95 | 1.58 |
| the first `settle` after a draw (the page reads its data and draws) | 76.7 | 58.0 |
| the `settle` after a second draw | 34.9 | 22.6 |
| a `settle` with nothing to wait for | 1.1 | 1.1 |
| one value typed (the same box ten times) | 16.9 | 10.7 |
| one value typed (two boxes in turn) | 10.4 | 7.7 |
| a button pressed (the first button of the page) | 0.24 | 0.11 |
| `box`, a box found by its label | 0.02 | 0.01 |
| `cleanUp` | 11.2 | 5.7 |

A test costs the draw and its settle (25 to 75 ms), 6 to 11 ms to take it down, and 8 to 17 ms for each change typed or
pressed, which draws the page again; looking for a box costs nothing, so a change that only made the lookups of one test
cheaper (the ten-take Levels test) was taken out. So a test with eight changes
cannot read under 0.1 s on this page, whatever the test does; what lowers every test is a smaller page to draw again, and
the form draws all five sections again at each change (observation O5003, item #1494).

### The readings of the whole change

Three runs of the 161 tests of the ten dom files on the last commit of the tests (`6d2d1b691`, runs 50473373800,
50473376215 and 50473544815, each in one fast request; the tests of the three runs are the same):

| | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| median of the tests (ms) | 91 | 67 | 77 |
| tests over 100 ms | 68 | 31 | 51 |
| tests over 150 ms | 22 | 1 | 13 |
| tests over 200 ms | 0 | 0 | 1 |

The same commit read 67 ms and 91 ms at the median in two runs, so one run says little of a test. Of the 483 readings one
was over 200 ms (0.2005 s, the bar's "takes one change back with its Undo"); no test read over 200 ms twice. Of the 161
tests, 113 have a median of the three readings of at most 100 ms (150 ms for the two tests that draw the whole page), 48
have more, 11 have more than 150 ms, and the highest is 189 ms. Before the change, 35 of 134 tests read 200 ms or more at
least once in the works from 1499 on (the engine's records, above); here 1 of 161 does in three runs.

Twelve of the slowest tests, each named alone in its own request on the same commit, read 62, 89, 102, 131, 136, 143, 148,
167, 180, 184, 207 and 222 ms; the two over 200 ms read 154 and 152 ms alone on an earlier commit of the same test code
(runs of commit `5520513d9`), so the swing of one test from one run to another is about 1.4 times.

The browser files, 24 named tests in one request (run 50472490310, commit `5520513d9`), read at most 0.166 s (the highest
before were 0.202 and 0.234 s); the tests of `settings.browser.test.tsx` and `SettingsView.browser.test.tsx` wait on a poll
every 5 ms, as three of them did, in place of the 50 ms the default waits, and the test of the ticked boxes draws the
Projects section alone.

### The file's page drawn twice, and a narrower page for adding a project

Among the slowest tests of those runs were the first tests of five files (the bar's first, 189 ms at the median; the
SettingsView's first, 178; Running's, 155; Others', 142; Projects', 134), though each file's page was already drawn once
before its first test. Drawing it twice in the `beforeAll` lowered them (the first test of each file: the median of the
three runs of `6d2d1b691` against the mean of the two runs 50475254251 and 50475420824 of the commit `21482a9b9`, which
draws the file's page twice and draws the tests of the Projects file on the Projects section alone; ms):

| file | Accounts | bar | Levels | Look | Others | Projects | Running | SettingsView | runouts |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| drawn once | 74 | 189 | 107 | 81 | 142 | 134 | 155 | 178 | 106 |
| drawn twice | 87 | 108 | 89 | 73 | 128 | 93 | 145 | 127 | 120 |

The runs of the two columns had a different mean over all tests (94, 70 and 83 ms against 76 and 93 ms), so the table is a
lead, not a test of the cause: the two columns are of different commits, and the Projects column also has the narrower page.

Three runs of the 162 tests of the ten dom files on the commit that draws the file's page twice (`79343964b`, runs
50475718610, 50475933747 and 50475936333, each in one fast request):

| | run 1 | run 2 | run 3 |
| --- | --- | --- | --- |
| median of the tests (ms) | 93 | 71 | 67 |
| tests over 150 ms | 21 | 4 | 2 |
| tests over 200 ms | 2 | 1 | 0 |

The median of the tests' medians is 75 ms; 45 tests have a median over 100 ms and 4 over 150 ms: "draws a control for each
key" (175 ms; it draws the whole page with a second program, as its point is that no key is drawn twice anywhere), the
ten-take Levels test (173; its takes depend on each other, so it is one test), "saves only what changed, a count as a
number" (169; a draft, a step, a save and the page read again are one flow) and "keeps the new row with what was typed in
it where the save is refused" (164). Three readings of 486 were over 200 ms and no test was over 200 ms in two of its three
readings.

The last of these four drew the four projects of the file; the tests of adding a project after the first draw the two
projects that name between them every machine of the table (`wf-agents` and `site`) and the new row. The 18 tests of the
Projects file then read at most 0.119 s in each of three runs (runs 50476155900, 50476157415 and 50476159874, commit
`2ce4f7520`), and that test read 116, 110 and 53 ms in them. The ten slowest tests of the three runs, each named alone in
its own request on that commit (runs 50476262117 to 50476282910), read 131, 184, 98, 115, 86, 61, 78, 85, 184 and 118 ms.
