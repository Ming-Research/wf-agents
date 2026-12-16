// Builds the page into dist/, which crates/page builds into the wf-agents binary. `npm run dev` serves the page with
// Vite and passes the interface's requests to a running `wf-agents flow page` (WF_AGENTS_URL, by default the port it
// takes); the engine refuses a request of another origin, so they are passed on as from its own, the Host and the
// Origin both the engine's. `npm run dev` also serves `console.html`, the console alone, which is not built.
//
// The page's tests are two Vitest projects, so that each file runs where it needs to and the browser starts only for
// the files that need it:
//   unit     - the tests in Node, and in happy-dom for a file that says so (`// @vitest-environment happy-dom`);
//   browser  - the tests in `*.browser.test.tsx`, which draw the page in a real Chromium: WebGL, layout, the pointer and
//              the keyboard are the browser's own, which happy-dom does not have. It runs after the unit project has
//              finished (`sequence.groupOrder`): a browser test waits on frames drawn in software WebGL, which a runner
//              busy with the unit tests stretches until a test nears its time limit, as the console's scroll test did
//              (#231). Its files run one at a time (`browser.fileParallelism`), for the same reason.
// Every test of the unit project goes through `src/no-unstubbed-fetch.ts` (`setupFiles`).
import { playwright } from '@vitest/browser-playwright';
import react from '@vitejs/plugin-react';
import { configDefaults, defineConfig } from 'vitest/config';
import { SKIPPED_VARIABLE, skippedTestFiles } from './build/skipped';
import { sourceStampPlugin } from './build/stamp';

// default: the development server reaches the engine at its own address where none is given; this is the tool's setting
// and not data.
const target = process.env.WF_AGENTS_URL ?? 'http://127.0.0.1:7490';

const BROWSER_TESTS = 'src/**/*.browser.test.tsx';

// The files of the tests that a run leaves out: those of the groups of `.config/nightly.toml` that its change does not
// touch, which the full workflow names (`build/skipped.ts`). A run that names none leaves out none.
const SKIPPED = skippedTestFiles(process.env[SKIPPED_VARIABLE]);

export default defineConfig({
  plugins: [react(), sourceStampPlugin()],
  build: {
    outDir: 'dist',
    emptyOutDir: true,
  },
  test: {
    // The page's own CSS is read as written, so that a test drawn in the browser is laid out as the page is; Vitest
    // otherwise gives every CSS file as empty.
    css: { include: [/\/src\/.+\.css/] },
    projects: [
      {
        extends: true,
        test: {
          name: 'unit',
          exclude: [...configDefaults.exclude, BROWSER_TESTS, ...SKIPPED],
          // A request a test did not stub fails it, naming the address (the file's own words say why).
          setupFiles: ['./src/no-unstubbed-fetch.ts'],
        },
      },
      {
        extends: true,
        // Pre-bundle the chart imports from src/graph/layout.ts. A reload during collection can make Vitest read
        // the runner from a module it has not initialized.
        optimizeDeps: { include: ['elkjs/lib/elk-api.js', 'elkjs/lib/elk.bundled.js'] },
        test: {
          name: 'browser',
          include: [BROWSER_TESTS],
          exclude: [...configDefaults.exclude, ...SKIPPED],
          // After the `unit` project, which has the default 0: the groups run from the lowest number to the highest,
          // and a project of a group starts when the one before has finished.
          sequence: { groupOrder: 1 },
          // A test waits on a condition (`expect.poll`) as long as it takes and no longer than ten seconds, and is
          // given a minute, as the Rust tests are: a wait costs nothing once its condition holds, and the machine that
          // runs the page's tests runs other work too. A second, vitest's bound for a poll, was crossed by a panel that
          // had not yet read its work and by a hover that had not yet tinted a choice; single tests took 13.5 s and
          // 12.7 s in one busy run (the page job of run 44449839225), against the 15 s a browser test is given by
          // default, which a poll of ten seconds would have met first. Only this project: the unit project polls
          // nothing, and its tests are given five seconds, except the scan of the page's sources, whose limit and
          // reason stand beside it.
          expect: { poll: { timeout: 10_000 } },
          testTimeout: 60_000,
          browser: {
            enabled: true,
            headless: true,
            provider: playwright(),
            // The window of a desktop; the page lays out for one.
            viewport: { width: 1280, height: 800 },
            // One file at a time. The files all draw in one Chromium, in software WebGL, and keep what the page keeps in
            // the one `localStorage` of its address: run together, they share the processor, so that what a page waits
            // for takes as long as the other files let it, and one file's keys are read by another's page.
            fileParallelism: false,
            // A failure is told in the test's log; the screenshot would be a file in the repository's tree.
            screenshotFailures: false,
            instances: [{ browser: 'chromium' }],
          },
        },
      },
    ],
  },
  server: {
    // The page's own directory and the repository's root above it, which the dev server and the tests may read: the
    // settings page's fixtures take the project's declaration, `wf-agents.toml` at the root, as it is written
    // (`src/system/fixtures.ts`), where `?fixtures` shows them and in the tests. The directory is named and not the file,
    // as a test that draws in happy-dom is asked for the file with `?raw` after its name, which no one file in the list
    // matches. The build does not read it.
    fs: { allow: ['.', '..'] },
    proxy: {
      '/api': { target, changeOrigin: true, headers: { origin: new URL(target).origin } },
    },
  },
});
