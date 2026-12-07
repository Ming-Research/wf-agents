// The guard of defaults on the page's code (principle nothing-passes-for-normal): no source that is not a test takes a
// missing value or a failure for another value without a comment `// default: <why>` beside it. The rule is in
// `default-reason.ts`; this file runs it on every file of the repository the project's declaration does not name as
// tests, and tests it on small sources. The other half of the guard, for Rust, is
// `crates/wf-agents/src/tests/silent.rs`.
//
// The rule runs through ESLint's `Linter` here, with comments that switch rules off ignored, and not only in
// `npm run lint`: a `/* eslint-disable */` cannot hide a place from it. Which files are tests is the declaration's
// `[tests].paths` of `wf-agents.toml`, read here and handed to `git ls-files` as the engine reads it, never a list
// kept beside it. A declaration or a listing that cannot be read, a source that does not parse and no source at all stop
// the guard.

import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { Linter } from 'eslint';
import { parse } from 'smol-toml';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';

import { defaultReason } from './default-reason';

const RULE = 'wf/default-reason';

interface Problem {
  line: number;
  fatal: boolean;
  message: string;
}

// What the rule, and nothing else, finds in a source: the lines of its reports, or the failure to read it.
function problems(code: string, file = 'source.tsx'): Problem[] {
  const config: Linter.Config = {
    files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
    languageOptions: {
      parser: tseslint.parser as unknown as Linter.Parser,
      parserOptions: { ecmaFeatures: { jsx: true } },
    },
    linterOptions: { noInlineConfig: true },
    plugins: { wf: { rules: { 'default-reason': defaultReason } } },
    rules: { [RULE]: 'error' },
  };
  return new Linter({ configType: 'flat' })
    .verify(code, [config], { filename: file })
    .filter((m) => m.fatal === true || m.ruleId === RULE)
    .map((m) => ({ line: m.line, fatal: m.fatal === true, message: m.message }));
}

const lines = (code: string): number[] => problems(code).map((p) => p.line);

// A function of three lines around a statement, the statement being on the second.
const around = (statement: string): string => `function f(a: number | undefined, b: () => void) {\n  ${statement}\n}\n`;

// Statements that take a value for what is missing or drop a failure, each on one line.
const DEFAULTS = [
  'const x = a ?? 0;',
  'let y: number | undefined; y ??= 1;',
  'const x = a || 0;',
  "const x = String(a) || '';",
  'const x = [a] || [];',
  'const x = a || undefined;',
  'let y = a; y ||= 0;',
  'try { b(); } catch { b(); }',
  'try { b(); } catch (e) { if (a) throw e; b(); }',
  'Promise.resolve().catch(() => 0);',
  'Promise.resolve().catch((e) => { if (a) throw e; });',
  'Promise.resolve().then(() => 1, () => 0);',
];

// Statements that do the same where the failure is refused, or that give no value of their own.
const REFUSALS = [
  'const x = a?.toFixed();',
  'const x = a || b;',
  'const x = a || true;',
  'const x = a && 0;',
  'try { b(); } catch (e) { b(); throw e; }',
  'try { b(); } catch (e) { throw new Error(String(e)); }',
  'Promise.resolve().catch((e) => { throw e; });',
  'Promise.resolve().then(() => 1);',
  'const x = [a].map((v) => v);',
];

describe('the rule finds each way to take a value for what is missing or to drop a failure', () => {
  it('on the line where there is no reason', () => {
    for (const statement of DEFAULTS) {
      expect(lines(around(statement)), statement).toEqual([2]);
    }
  });

  it('and leaves it be where the reason is on the line, in a comment above it or in a JSX container', () => {
    for (const statement of DEFAULTS) {
      expect(lines(`function f(a: number | undefined, b: () => void) {\n  // default: none is no count\n  ${statement}\n}\n`), statement)
        .toEqual([]);
      expect(lines(`function f(a: number | undefined, b: () => void) {\n  ${statement} // default: none is no count\n}\n`), statement)
        .toEqual([]);
      expect(lines(`function f(a: number | undefined, b: () => void) {\n  /* default: none is no count */\n  ${statement}\n}\n`), statement)
        .toEqual([]);
    }
  });

  it('and passes what refuses the failure or gives no value of its own', () => {
    for (const statement of REFUSALS) {
      expect(lines(around(statement)), statement).toEqual([]);
    }
  });
});

describe('the reason must stand on the line or in the comments that end directly above it', () => {
  // Each case is named in plain words, so that `run_tests` can name it: a title with a backslash in it cannot be.
  const cases: [string, string, string, boolean][] = [
    ['a reason on the line directly above', '// default: none is no count', '', true],
    ['a reason first in a run of comment lines above', '// default: none is no count\n  // and the caller says so', '', true],
    ['a reason last in a run of comment lines above', '// the caller says so\n  // default: none is no count', '', true],
    ['a reason with a blank line between it and the code', '// default: none is no count', '\n', false],
    ['a reason with code between it and the code', '// default: none is no count\n  const k = 1;', '', false],
    ['an empty reason', '// default:', '', false],
    ['a reason of blanks only', '// default:   ', '', false],
    ['a comment that gives no reason', '// the caller says so', '', false],
    ['a marker that begins with a capital letter', '// Default: none is no count', '', false],
    ['a reason after code on the line above', 'const k = 1; // default: none is no count', '', false],
  ];
  for (const [title, comment, between, passes] of cases) {
    it(`${title} ${passes ? 'passes' : 'is found'}`, () => {
      const code = `function f(a: number | undefined) {\n  ${comment}\n${between}  const x = a ?? 0;\n}\n`;
      const last = code.split('\n').length - 2;
      expect(lines(code)).toEqual(passes ? [] : [last]);
    });
  }

  it('is the one in the container beside the code among the children of an element', () => {
    const code = [
      'export function F({ a }: { a?: string }) {',
      '  return (',
      '    <p>',
      '      {/* default: no name is the empty text */}',
      '      {a ?? ""}',
      '      {a ?? ""}',
      '    </p>',
      '  );',
      '}',
      '',
    ].join('\n');
    expect(lines(code)).toEqual([6]);
  });

  it('is not the comment of the line before when that comment follows code', () => {
    const code = 'const a = 1 as number | undefined;\nconst x = a ?? 0; // default: none is no count\nconst y = a ?? 1;\n';
    expect(lines(code)).toEqual([3]);
  });
});

describe('the rule cannot be switched off from the source it reads', () => {
  it('by a comment that disables all rules, or this one by name', () => {
    expect(lines('/* eslint-disable */\nconst a = 1 as number | undefined;\nconst x = a ?? 0;\n')).toEqual([3]);
    expect(
      lines(`const a = 1 as number | undefined;\n// eslint-disable-next-line ${RULE}\nconst x = a ?? 0;\n`),
    ).toEqual([3]);
  });
});

describe('a source that does not parse stops the guard', () => {
  it('as a failure of its own and not as a source with nothing to find', () => {
    const found = problems('const x = ;\n');
    expect(found.length).toBe(1);
    expect(found[0].fatal).toBe(true);
  });
});

// The paths of the project's tests that its declaration names, or why they cannot be read.
function declaredTests(declaration: string): string[] {
  const table = parse(declaration) as unknown as { tests?: { paths?: unknown } };
  const paths = table.tests?.paths;
  if (!Array.isArray(paths)) throw new Error('wf-agents.toml has no `[tests]` with `paths`');
  if (paths.length === 0) throw new Error('`[tests].paths` of wf-agents.toml is empty');
  return paths.map((p) => {
    if (typeof p !== 'string') throw new Error('a path of `[tests].paths` of wf-agents.toml is not a text');
    return p;
  });
}

// The pathspec that leaves out what a pathspec takes in, with its magic kept.
function excluding(spec: string): string {
  const open = spec.startsWith(':(') ? spec.indexOf(')') : -1;
  return open < 0 ? `:(exclude)${spec}` : `:(exclude,${spec.slice(2, open)})${spec.slice(open + 1)}`;
}

// The files `git` tracks that the pathspecs take in, each under `root`; git failing, or listing none, stops the guard.
function tracked(root: string, specs: string[]): string[] {
  const listed = execFileSync('git', ['-C', root, 'ls-files', '-z', '--', ...specs], {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
  const files = listed.split('\0').filter((name) => name !== '');
  if (files.length === 0) throw new Error(`git ls-files lists no source for ${JSON.stringify(specs)}`);
  return files.map((name) => join(root, name));
}

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');

// Every TypeScript or script source of the page that the declaration does not name as tests.
function sources(root: string): string[] {
  const tests = declaredTests(readFileSync(join(root, 'wf-agents.toml'), 'utf8'));
  return tracked(root, [
    ...['ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs'].map((extension) => `:(glob)client/**/*.${extension}`),
    ...tests.map(excluding),
  ]);
}

describe('the declaration and the listing the guard reads', () => {
  it('give the paths of the tests, or say why they cannot', () => {
    expect(declaredTests('[tests]\npaths = [":(glob)a/**", "b"]\n')).toEqual([':(glob)a/**', 'b']);
    expect(() => declaredTests('[ci]\nx = 1\n')).toThrow('no `[tests]`');
    expect(() => declaredTests('[tests]\nexpected = []\n')).toThrow('no `[tests]`');
    expect(() => declaredTests('[tests]\npaths = []\n')).toThrow('empty');
    expect(() => declaredTests('[tests]\npaths = [1]\n')).toThrow('not a text');
    expect(() => declaredTests('[tests\n')).toThrow(/Invalid TOML/);
  });

  it('turn a pathspec of the declaration into the one that leaves it out', () => {
    expect(excluding(':(glob)client/**/*.test.ts')).toBe(':(exclude,glob)client/**/*.test.ts');
    expect(excluding('client/src/testing.ts')).toBe(':(exclude)client/src/testing.ts');
  });

  it('stop the guard where no source is listed, or the listing fails', () => {
    expect(() => tracked(ROOT, [':(glob)client/**/no-such-source-of-the-page.ts'])).toThrow('lists no source');
    expect(() => tracked(join(ROOT, 'no-such-directory'), [':(glob)**/*.ts'])).toThrow(/git/);
  });

  it('stop the guard where the declaration cannot be read or names no tests', () => {
    const dir = mkdtempSync(join(tmpdir(), 'default-reason-'));
    try {
      expect(() => sources(dir)).toThrow('wf-agents.toml');
      writeFileSync(join(dir, 'wf-agents.toml'), '[ci]\nx = 1\n');
      expect(() => sources(dir)).toThrow('no `[tests]`');
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it('read the page’s sources and leave out its tests', () => {
    const files = sources(ROOT).map((f) => f.slice(ROOT.length + 1));
    for (const read of [
      'client/vite.config.ts',
      'client/build/stamp.ts',
      'client/eslint.config.js',
      'client/src/guard/default-reason.ts',
    ]) {
      expect(files, read).toContain(read);
    }
    for (const left of ['client/src/guard/default-reason.test.ts', 'client/src/testing.ts']) {
      expect(files, left).not.toContain(left);
    }
  });
});

// The places in `files`, each under `root`, where a missing value or a failure is taken for another without a reason, or
// where a source does not parse: one text for each, from the file's path under `root` and its line. A file is read as
// the kind its extension says it is, so that a `.ts` source is not read as JSX.
function findings(root: string, files: string[]): string[] {
  const found: string[] = [];
  for (const file of files) {
    const name = file.endsWith('x') ? 'source.tsx' : `source${file.slice(file.lastIndexOf('.'))}`;
    for (const problem of problems(readFileSync(file, 'utf8'), name)) {
      found.push(`${file.slice(root.length + 1)}:${problem.line}: ${problem.fatal ? 'does not parse: ' : ''}${problem.message}`);
    }
  }
  return found;
}

describe('the scan of the sources', () => {
  it('reads each file as its kind and gives the path and line of each place', () => {
    const dir = mkdtempSync(join(tmpdir(), 'default-reason-'));
    try {
      const write = (name: string, code: string): string => {
        writeFileSync(join(dir, name), code);
        return join(dir, name);
      };
      const files = [
        // An angle-bracket assertion parses in a `.ts` source and not in a JSX one.
        write('assertion.ts', 'const a = 1 as number | undefined;\nconst b = <number>a;\nconst x = a ?? 0;\n'),
        write('view.tsx', 'export const F = ({ a }: { a?: string }) => (\n  <p>{a ?? ""}</p>\n);\n'),
        write('script.mjs', "const a = process.argv[2];\nconst x = a || 'none';\n"),
        write('clean.ts', 'export const k = 1;\n'),
        write('last.js', 'const a = process.argv[2];\nconst x = a ?? 0;\n'),
      ];
      expect(findings(dir, files).map((f) => f.split(': ')[0])).toEqual([
        'assertion.ts:3',
        'view.tsx:2',
        'script.mjs:2',
        'last.js:2',
      ]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe('the page’s sources that are not tests', () => {
  // The scan parses every source of the page, so its time grows with the page's code and stretches when the runner is
  // busy with other jobs: 0.9 to 1.7 s on the fast workflow's runner, 2.3 s and 5.6 s on the full workflow's, where the
  // five seconds the other tests of the unit project are given made it fail. A test that has read every file ends, so
  // a minute, as the Rust tests and the browser project are given, costs nothing when it holds. Parsing is 0.50 to
  // 0.66 s of it, and a `Linter` and configuration shared by the files took as long as a new one for each.
  it('take no missing value or failure for another without saying why beside the code', { timeout: 60_000 }, () => {
    const found = findings(ROOT, sources(ROOT));
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });
});
