# What running the page's browser files one at a time costs

Whom it serves: the decision `the-pages-browser-tests-run-one-file-at-a-time` of `design/decisions/testing.md`, which
cites it, and whoever next changes how the browser project runs its files. It is kept until the browser project's files
or the machine they run on change enough to measure again.

Each claim says how it is known: (read) from the code or the logs, (measured) by the runs below.

## The question

The browser project drew its files together in one Chromium (software WebGL, one shared `localStorage`). The change
runs them one at a time (`browser.fileParallelism: false` in `client/vite.config.ts`). What does that add to the stage's
wall time, and what does it do to the first test of the file `named.browser.test.tsx`, which failed with an empty
window after 10 s of polling in the full CI?

No result that would reject the change was written down before the runs: the owner asked for the cost to be measured,
so this is a measure of a cost, and what it found is said as found.

## The runs

Two commits that differ in one setting (measured). `b8eea7043` has `fileParallelism: false`; `3d4963fcb` is the same
commit with the setting taken away, so the files run together as they did on main. Each commit was run six times by the
fast workflow, started by hand on the commit's own branch with the same 165 names of the browser project's tests
(`gh workflow run fast.yml`), in the order before, after, before, after and so on. Each run ran the browser project
alone: 24 files and 141 tests, every one passed in all twelve runs. The stage is the `Duration` line of the step
`Test the page`, from vitest's own report.

All twelve runs were started within about a minute, so they ran together on the owner's machine beside the runs of
other works. Every time below includes that load; a machine at rest would give smaller times, and the cost of running
in turn there is not measured.

Runs (the number after the pair is the run's id on GitHub): before 46255184179, 46255195165, 46255199898,
46255205117, 46255211036, 46255216333; after 46255192461, 46255197646, 46255202356, 46255208166, 46255213739,
46255219144.

## What they measured

Seconds. "Console file" is `console.browser.test.tsx` (75 of the 141 tests). "Other 23 files" is the sum of the other
files' own times: where the files run together these overlap each other and the console file, and where they run in
turn they add up. "`ticks Done`" is the first test of `named.browser.test.tsx`.

| Pair | Stage before | Stage after | After less before | Console file before | after | Other 23 files before | after | `named` file before | after | `ticks Done` before | after |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 234.5 | 236.2 | +1.7 | 231 | 213 | 59 | 18 | 21.5 | 5.1 | 6.1 | 1.4 |
| 2 | 233.2 | 234.3 | +1.0 | 228 | 204 | 72 | 25 | 24.5 | 8.6 | 8.5 | 3.1 |
| 3 | 227.8 | 242.3 | +14.5 | 224 | 216 | 59 | 21 | 19.6 | 5.5 | 6.0 | 2.0 |
| 4 | 225.2 | 230.3 | +5.1 | 221 | 203 | 60 | 22 | 19.2 | 5.7 | 5.7 | 2.2 |
| 5 | 199.5 | 209.2 | +9.7 | 196 | 179 | 50 | 25 | 15.6 | 10.2 | 4.5 | 4.0 |
| 6 | 159.8 | 170.6 | +10.8 | 155 | 146 | 63 | 18 | 20.6 | 4.6 | 5.8 | 1.6 |
| Median | 226.5 | 232.3 | +7.4 | 222 | 204 | 59 | 21 | 20.1 | 5.6 | 5.9 | 2.1 |

- The stage took longer in turn in all six pairs: 7.4 s more at the median (3.3 %), between 1.0 s and 14.5 s more.
- The console file alone is about nine tenths of the stage in both settings, so the files that now wait their turn add
  little: about 21 s of the other files' own time, laid beside the console file's 204 s.
- The first test of `named` took 5.9 s at the median where the files ran together (4.5 s to 8.5 s) and 2.1 s in turn
  (1.4 s to 4.0 s); the whole file took 20.1 s and 5.6 s.

## What they do not show

- The time on a machine at rest, and the stage inside the full CI, where the unit project's tests run before it.
- Whether the one-in-a-few failures of `named` and the pixel test (the background of item #389) come back in turn: six
  passes of each setting cannot tell a failure that came once in a few runs from none. The cause of each is in the
  tests' own change; this only measures time.
