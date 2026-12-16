# When Chromium cannot import a test file

This record is for maintainers of the page tests investigating collection failures (#1428).
Keep it while the browser project uses Vitest with Vite's dependency optimizer.

## Result

Running browser test files one at a time still allows an import failure. In a [controlled Chromium run](https://github.com/Ming-Research/wf-agents/actions/runs/49798197151/job/153423128100),
Vite finished bundling two chart dependencies between Vitest setting the runner and
the test registering its suite. The suite used a new module URL where the runner was
undefined. Pre-bundling those two imports in the browser project kept one URL through
collection and both files passed.

This shows a way to produce the original error and remove its trigger. The original log
lacks the starting cache and module URLs. None of the later full jobs examined below
showed a second occurrence in normal use. The trials do not estimate how often it happens.

## What failed

In the [full page job](https://github.com/Ming-Research/wf-agents/actions/runs/46229945254/job/141243316253)
on 29 November 2026, Vitest warned of an unexpected reload. Vite reported optimizing
`elkjs/lib/elk-api.js` and `elkjs/lib/elk.bundled.js` and reloading at 05:37:54 UTC.
At 05:37:56 Vitest reported zero tests in `src/limits.browser.test.tsx`. The final report named
that file, an import failure and a TypeError reading `config` at its first `describe` (line 8).
All 849 collected tests passed. The command exited with 1. The file itself appears as the failed
test in [the archived results](touched-tests-replay/failed-classified.csv) for W562.

The [fast job](https://github.com/Ming-Research/wf-agents/actions/runs/46230224068/job/141244160425)
checked out the same commit, `27e32866334f1e9871760be400037e0a34cf3298`, on another runner.
It listed browser tests before running only the limits file, which passed. The full job kept
`client/node_modules` across checkouts with an install conditional on the lock. Its log does
not say what Vite had cached.

## What would count as a reproduction

PR593 (`e319263e63`) set `browser.fileParallelism` to false. The [earlier comparison](browser-files-in-turn-measured.md)
ran the browser project alone and reported passes in both modes. It did not control the
optimizer cache. W389's evidence left the import failure open.

The question was whether late discovery can interrupt collection with the files run in turn.
Count only an import failure in Chromium with the same error at suite registration. A reload
alone, a failing test body or a failed setup step does not qualify. Reject the explanation if
the same error persists without the reload. A fix must let the original tests pass and still
fail the file and the command on a real import error.

## Cold start

The [full replay](https://github.com/Ming-Research/wf-agents/actions/runs/49793865507/job/153408117140)
on 16 December 2026 used the original `client` tree (`3c87163353`) and lock on a GitHub-hosted
runner in place of the original self-hosted runner. It ran the full page command with Node
24.21.0, Vitest 4.1.12, Vite 7.3.7, Playwright 1.64.1 and elkjs 0.11.1. The job checked that
`node_modules/.vite` was absent. With `DEBUG=vite:deps`, the initial scan found both imports.
There was no reload message. All 850 tests reached the report. The exit was 1 for an assertion
in `src/system/waited.browser.test.tsx` about tiles wrapping. That assertion ran after import.

## Coverage of full checks

On 16 December the engine had 242 distinct GitHub run IDs for wf-agents full `ci.yml` checks
with a `page tests` verdict through run 49792006945. Count a run once across works in a lot.
Join `timed` to `timed_jobs` by work and position and select by job name and verdict before
looking at individual tests. This would include a job that failed before any test started.
225 passed and 17 failed. The limits test passed in each of those runs. The jobs span
7 to 16 December UTC.

I checked the failed jobs' logs for failed suites, import errors, zero-test files and the
error reading `config`. Each showed a passing limits file and at least one named test failure.
None showed the import error. The GitHub run numbers were

```
48665155540 48669988535 48888952422 48902007744 48913613823 48913616756
48916269167 48917502695 48918763219 48920488820 48920780699 48947068248
48973401162 49004697039 49477626765 49493183737 49500167579
```

Earlier full checks have no run ID in the store. Six records with a failed page job
(`852058d2a3`, `4baf82e53b`, `97801819b5`, `4c3f2324af`, `af6556b542`, `5b28b3cc8a`)
used serial browser files. Each recorded at least one named page test failure and a pass
for the limits test. Another 137 records have a passing job and 135 have no job verdict.
Of the 135, 134 report a pass for the limits test. The only failed browser test named
after its file belonged to W562 at position 201. The store now gives `d11fd6e1ad` there.
Its Git tree is identical to the tree of `27e3286633` in the original job log.
These records cannot give a complete count of jobs that stopped before collection.

## Making late discovery observable

In [the first paired trial](https://github.com/Ming-Research/wf-agents/actions/runs/49795495646/job/153413729420),
the warm-up omitted the two browser files importing `App`, `flowline` and `flows`.
The optimizer metadata then contained neither chart dependency. The trial restored both
files and copied the same optimizer cache into each run. It selected the flow view and
limits tests in the browser project. Both the original and serial commands exited with 0.
The log filter treated the debug output as binary, so this trial cannot say whether Vite reloaded.

The [traced trial](https://github.com/Ming-Research/wf-agents/actions/runs/49796564478/job/153417451437)
on 16 December used the same original client and read the debug output as text. The last
pair used `src/graph/layout.ts` as browser setup. This puts the chart imports between
[setting the runner and importing the test](https://github.com/vitest-dev/vitest/blob/v4.1.12/packages/runner/src/collect.ts#L59-L74)
even with one file.

| Browser run | Initial cache | What the log showed | Limits file | Exit |
| --- | --- | --- | --- | --- |
| Flow view and limits, parallel | Partial | Late discovery, no reload message | Passed | 0 |
| Same selection, serial | Partial | Late discovery, reload message after the limits result | Passed | 0 |
| Layout in setup, serial | Complete | One runner URL version, `f7bcf702` | Passed | 0 |
| Same setup, serial | Partial | Reload before limits, runner URLs with `60ff7e71` then `18438392` | Zero tests, import failed reading `config` at line 8 | 1 |

The last two runs changed only the optimizer cache. In the failing run Vite transformed
both `vitest/dist/index.js` and `@vitest/runner/dist/index.js` under both versions.
The source explains why that matters. [Vite 7.3.7](https://github.com/vitejs/vite/blob/v7.3.7/packages/vite/src/node/plugins/resolve.ts#L835-L845)
uses the optimizer's browser hash in the URLs of excluded dependencies.
[Vitest 4.1.12](https://github.com/vitest-dev/vitest/blob/v4.1.12/packages/runner/src/suite.ts#L230-L242)
sets the runner in module scope and [reads its configuration](https://github.com/vitest-dev/vitest/blob/v4.1.12/packages/runner/src/suite.ts#L499)
when defining a suite. The last trial below checks that state directly.

## Check on the current client

The candidate used [Vite's explicit includes](https://v7.vite.dev/guide/dep-pre-bundling#customizing-the-behavior)
for the two imports in `src/graph/layout.ts`. It set `optimizeDeps.include` beside `test`
in the browser project of `client/vite.config.ts`. The trial checked a fresh cache too,
since changing an optimizer setting can invalidate the old cache once.

```ts
optimizeDeps: { include: ['elkjs/lib/elk-api.js', 'elkjs/lib/elk.bundled.js'] },
```

The [current client trial](https://github.com/Ming-Research/wf-agents/actions/runs/49797477113/job/153420618248)
on 16 December used the hosted page action and client tree `c7b5af993b`. It restored
`node_modules` without a Vite cache. The trial therefore built the partial cache itself.
It also left out `src/works/WorksList.browser.test.tsx` during warm-up as this client has
three browser files importing `App`. The trial restored all three and checked the source
diff before using the cache.

| Case in the log | What happened in Chromium | Command exit |
| --- | --- | --- |
| ordinary | The current serial project found both dependencies late and Vite reloaded. Both flow view tests and the limits test passed. | 0 |
| before | With layout in setup and the same starting cache, the runner URL changed from `7b28b9d2` to `167957ee`. The limits file failed to import at line 8 reading `config`. JUnit named the file as a failure. | 1 |
| after | Only the browser project's `optimizeDeps.include` changed. Vite rebuilt the cache on startup. No reload message appeared. JUnit reported the limits test by name and it passed. | 0 |
| fresh | The cache made with both includes already held both imports before the three files returned. Without the extra setup, all three selected tests passed with one runner URL version, `b295fb35`. | 0 |
| broken | A module imported by the limits file threw `chart-import-control`. The waits file passed. Vitest reported an import failure with that cause and JUnit reported one failure against the limits file. | 1 |

The last command set the job's exit status. The job was meant to fail there.

## Reproducing the failure with the two existing files

The [two-file trial](https://github.com/Ming-Research/wf-agents/actions/runs/49798197151/job/153423128100)
used the same client on 16 December 2026. It had no extra browser setup. The switch test in
`src/flowline.browser.test.tsx` opened the chart. Both flow view tests passed in both runs.

To reproduce in a disposable CI checkout, use these steps for each configuration.

1. Start with an empty Vite cache. Set the three browser files importing `App` aside and
   run only `src/limits.browser.test.tsx` in the browser project. Save the optimizer's `deps`
   directory under `node_modules/.vite/vitest`, including `_metadata.json`. Restore the
   three files. Keep only that optimizer directory from the warm-up, so the previous test
   results do not influence file order.
2. Run the page tests from `client` with the default and JUnit reporters, the arguments
   `--project browser src/flowline.browser.test.tsx src/limits.browser.test.tsx` and
   `DEBUG=vite:deps,vite:transform`. Use the same probe in warm-up and replay.
   Its middleware checks the request for the limits module with a `browserv` query.
   It reads `server.environments.client.depsOptimizer.metadata` and waits only for
   `discovered['elkjs/lib/elk-api.js']?.processing` if already pending. A transform of
   the runner logs `import.meta.url` at assignment and at suite registration, with
   `typeof runner` at registration. Both tests keep their original source. A run with no
   pending bundle in the original configuration cannot show the effect of that overlap.

| Browser configuration | Limits request | Runner assignment | Suite registration | Command result |
| --- | --- | --- | --- | --- |
| Serial | Pending, then Vite reported a reload | `6cf1600e` | `9bb69378`, runner undefined | 0 limits tests, line 8 failed reading `config`, exit 1 |
| Serial with both includes | Ready, no reload | `ffb2190c` | `ffb2190c`, runner object | All 3 tests passed, exit 0 |

The versions in the table are values of `v` on the same runner module path. The job kept
the failing command's exit status while running both configurations. Running files
in turn did not make the first file's pending optimization finish before the next import.
The comparison controlled that overlap. It cannot establish the timing of the original job
or rule out future late discovery of a different dependency.
