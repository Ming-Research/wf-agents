import { afterEach, describe, expect, it, vi } from 'vitest';
import { configDefaults } from 'vitest/config';
import { SKIPPED_VARIABLE, skippedTestFiles } from './skipped';

describe('the files of the page tests that a run leaves out', () => {
  it('are none where the variable is not set or is empty, and the list where it holds one', () => {
    expect(skippedTestFiles(undefined)).toEqual([]);
    expect(skippedTestFiles('')).toEqual([]);
    expect(skippedTestFiles('["src/a.browser.test.tsx","src/b.test.ts"]')).toEqual(['src/a.browser.test.tsx', 'src/b.test.ts']);
  });

  it('are refused, naming the variable, where it holds anything but a list of paths', () => {
    for (const text of ['not json', '{"a":1}', '"src/a.test.ts"', '[1]', '[""]', '["src/a.test.ts",null]']) {
      expect(() => skippedTestFiles(text), text).toThrow(/WF_AGENTS_PAGE_SKIP/);
    }
  });
});

interface Project {
  test: { name: string; include?: string[]; exclude: string[] };
}

/** The projects of the page's tests, as the configuration reads the variable when it is read. */
async function projects(value: string | undefined): Promise<Project[]> {
  vi.stubEnv(SKIPPED_VARIABLE, value);
  vi.resetModules();
  const { default: config } = await import('../vite.config');
  return config.test?.projects as unknown as Project[];
}

describe('the configuration of the page tests', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('leaves the named files out of the Node project and the browser project alike', async () => {
    const named = ['src/console/console.browser.test.tsx', 'src/a.test.ts'];
    const read = await projects(JSON.stringify(named));
    expect(read.map((project) => project.test.name)).toEqual(['unit', 'browser']);
    for (const project of read) expect(project.test.exclude, project.test.name).toEqual(expect.arrayContaining(named));
  });

  it('leaves none out where no file is named, the default exclusions staying', async () => {
    for (const value of [undefined, '']) {
      const [unit, browser] = await projects(value);
      expect(unit.test.exclude).toEqual([...configDefaults.exclude, 'src/**/*.browser.test.tsx']);
      expect(browser.test.exclude).toEqual(configDefaults.exclude);
    }
  });
});
