// The files of the page's tests that a run leaves out: those of the groups of `.config/nightly.toml` that the change
// being tested does not touch. The full workflow (`.github/workflows/ci.yml`) gives them in the variable
// `WF_AGENTS_PAGE_SKIP` as a JSON list of paths from `client/`, and gives none (an empty variable) to a run that
// leaves none out; `vite.config.ts` leaves them out of both projects of the page's tests.

/** The variable that holds the list. */
export const SKIPPED_VARIABLE = 'WF_AGENTS_PAGE_SKIP';

/** The files the variable names; none where it is not set or empty, and an error where it is not a list of paths. */
export function skippedTestFiles(text: string | undefined): string[] {
  if (text === undefined || text === '') return [];
  let files: unknown;
  try {
    files = JSON.parse(text);
  } catch (why) {
    throw new Error(`${SKIPPED_VARIABLE} is not JSON: ${text} (${String(why)})`);
  }
  if (!Array.isArray(files) || !files.every((file) => typeof file === 'string' && file !== '')) {
    throw new Error(`${SKIPPED_VARIABLE} is not a JSON list of paths: ${text}`);
  }
  return files as string[];
}
