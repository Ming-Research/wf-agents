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
