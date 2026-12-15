// The guard of the page's sources: what the page's code is read for as text, not for what it does. Its rules read every
// source the project's declaration does not name as tests, in one pass of one `Linter`, so that each file is parsed once:
//
// - `default-reason.ts` (principle nothing-passes-for-normal): no source takes a missing value or a failure for another
//   without a comment `// default: <why>` beside it.
// - `words-in-the-catalogue.ts` (principle one-catalogue-of-words): no source of `client/src` says words of the page
//   outside its catalogue, `client/src/words.ts` and `client/src/works/words.ts`. It does not read `client/src/guard/`,
//   which holds the checks' own words, nor `client/build`, `vite.config.ts` and `eslint.config.js`, the build's and
//   lint's: only `client/src` is sent to the page.
// - `kept-text-fields.ts` (principle typed-words-are-kept): the page's native text fields belong to draft controls or
//   to an existing Settings field that saves its own edits. Secret inputs keep nothing.
//
// The other half of the guard of defaults, for Rust, is `crates/repo_rules/src/silent.rs`.
//
// The rules run through ESLint's `Linter` here, with comments that switch rules off ignored, and not only in
// `npm run lint`: a `/* eslint-disable */` cannot hide a place from them. Which files are tests is the declaration's
// `[tests].paths` of `wf-agents.toml`, read here and handed to `git ls-files` as the engine reads it, never a list
// kept beside it. A declaration or a listing that cannot be read, a source that does not parse and no source at all stop
// the guard. Each rule has its own tests of what it finds and its own test of the page; the scan the page's tests read is
// made once, by the first of them that runs, in this one file's process.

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
import { keptTextFields } from './kept-text-fields';
import { wordsInTheCatalogue } from './words-in-the-catalogue';

const RULE = 'wf/default-reason';
const WORDS = 'wf/words-in-the-catalogue';
const DRAFTS = 'wf/kept-text-fields';

// The sources the words rule leaves be, besides tests and `client/src/guard/`, each with why.
// The two files that are the catalogue.
const CATALOGUE = ['client/src/words.ts', 'client/src/works/words.ts'];
// Made-up data: it stands for what the engine and the agents give, such as an agent's talk, and not for the page's own words.
const MADE_UP = [
  'client/src/console/mock.ts',
  'client/src/console/fake.ts',
  'client/src/console/architect.fixtures.ts',
  'client/src/console/replies.fixtures.ts',
];
// Test support: its words are inputs and failures of tests, and are never drawn on the page.
const TEST_SUPPORT = ['client/src/system/settings/harness.tsx', 'client/src/no-unstubbed-fetch.ts'];
const LEFT_BE = [...CATALOGUE, ...MADE_UP, ...TEST_SUPPORT];

// The sources of other views that still say words of the page outside its catalogue, each view with the files its own work
// moves. This list is the exception of decision the-words-check-reads-the-whole-page-but-the-files-not-yet-moved: a source
// outside it, new or old, has none, and it only shrinks: the test of the list fails for a file that no longer has one, so a
// view that is moved strikes its files out, and the list goes when the last is.
const NOT_YET_MOVED: [string, string[]][] = [
  [
    'the frame of the page and the parts the views share',
    [
      'client/src/App.tsx',
      'client/src/Chart.tsx',
      'client/src/Engine.tsx',
      'client/src/FlowsList.tsx',
      'client/src/FormTree.tsx',
      'client/src/Side.tsx',
      'client/src/accent.ts',
      'client/src/diagram.tsx',
      'client/src/marks.tsx',
      'client/src/parts.tsx',
      'client/src/served.ts',
    ],
  ],
  [
    'the console',
    [
      'client/src/console/ItemWindow.tsx',
      'client/src/console/diff.tsx',
      'client/src/console/find.tsx',
      'client/src/console/help.tsx',
      'client/src/console/index.tsx',
      'client/src/console/items.ts',
      'client/src/console/projects.tsx',
      'client/src/console/real.ts',
      'client/src/console/snap.ts',
      'client/src/console/track.tsx',
    ],
  ],
  ['the flow chart', ['client/src/graph/FlowChart.tsx', 'client/src/graph/Viewer.tsx', 'client/src/graph/draw.tsx']],
  [
    'the works view',
    [
      'client/src/works/History.tsx',
      'client/src/works/Round.tsx',
      'client/src/works/StepPanel.tsx',
      'client/src/works/Told.tsx',
      'client/src/works/Usage.tsx',
      'client/src/works/WorkView.tsx',
      'client/src/works/WorksList.tsx',
      'client/src/works/marks.tsx',
      'client/src/works/outline.ts',
      'client/src/works/pages.ts',
      'client/src/works/placing.ts',
      'client/src/works/source.ts',
    ],
  ],
];
const UNMOVED = new Set(NOT_YET_MOVED.flatMap(([, files]) => files));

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

// The lines the guard of words finds in a source, as the page's scan configures it, or `fatal` where it does not parse.
function wordsFound(code: string, file = 'client/src/view.tsx'): (number | 'fatal')[] {
  return new Linter({ configType: 'flat', cwd: ROOT })
    .verify(code, pageConfigs(), { filename: file })
    .filter((m) => m.fatal === true || m.ruleId === WORDS)
    .map((m) => (m.fatal === true ? 'fatal' : m.line));
}

// What the rule of words finds, each as the language of the source says it is a text of the page: the text of an element,
// a word of a title or an aria-label however short, and a sentence in a string or a template anywhere else. Each of these
// is a source that says the words where it draws them. Fails where one is not found.
describe('the rule of words finds a text of the page written where it is drawn', () => {
  const found: [string, string][] = [
    ['a sentence between the tags of an element', 'export const F = () => <p>Show changes</p>;\n'],
    ['one word between the tags of an element', 'export const F = () => <p>Project</p>;\n'],
    ['a sentence in a title', 'export const F = () => <p title="Show changes" />;\n'],
    ['one word in an aria-label', 'export const F = () => <b aria-label="Less" />;\n'],
    ['one word in a placeholder in a container', 'export const F = () => <input placeholder={"Name"} />;\n'],
    ['one word in an alt', 'export const F = () => <img alt="Chart" />;\n'],
    ['one word on one side of a choice in a title', 'export const F = (a: boolean) => <b title={a ? "Less" : undefined} />;\n'],
    ['a sentence in a template literal', 'export const a = (n: number) => `In ${n} days, one work spent`;\n'],
    ['a sentence in a string of a statement', 'export const a = "Show changes";\n'],
    ['a sentence among the words of an array', 'export const a = ["Project", "In use now"];\n'],
    ['a sentence in a property of an attribute that is no list of the guard', 'export const F = () => <T label="The slots of each project" />;\n'],
  ];
  for (const [title, code] of found) {
    it(`${title}`, () => {
      expect(wordsFound(code)).toEqual([1]);
    });
  }

  it('on the line it stands on, in a source of several lines', () => {
    expect(wordsFound('export const x = 1;\nexport const F = () => (\n  <p>\n    Show changes\n  </p>\n);\n')).toEqual([3]);
  });
});

// What the rule of words leaves be, each a place that holds no word of the page: the names of the markup, the source of an
// import or an export, a property's name, the operand of a comparison, a case, a directive, a single word passed on in a
// variable, a template with no words, and the text of an element that is only marks. Fails where one is found.
describe('the rule of words leaves be what is no word of the page', () => {
  const left: [string, string][] = [
    ['a list of classes', 'export const F = () => <p className="stepper unsaved" />;\n'],
    ['a list of classes in a choice', 'export const F = (a: boolean) => <p className={a ? "mono unsaved-row" : "mono"} />;\n'],
    ['a key', 'export const F = () => <p key="two words" />;\n'],
    ['a role', 'export const F = () => <p role="two words" />;\n'],
    ['a kind and a type', 'export const F = () => <p kind="two words" type="two words" name="two words" id="two words" />;\n'],
    ['the rel and the target of a link', 'export const F = () => <a rel="noopener noreferrer" target="two words" />;\n'],
    ['a data attribute', 'export const F = () => <p data-note="two words" />;\n'],
    ['the source of an import', 'import x from "two words";\nexport default x;\n'],
    ['the source of an export', 'export { x } from "two words";\n'],
    ['the name of a property', 'export const a = { "two words": 1 };\n'],
    ['an operand of a comparison', 'export const f = (x: string) => x === "two words" || "more words" !== x;\n'],
    ['a case', 'export const f = (x: string) => { switch (x) { case "two words": return 1; default: return 0; } };\n'],
    ['a directive', '"use strict";\nexport const a = 1;\n'],
    ['a type of a text', 'export type T = "two words" | "more words";\n'],
    ['one word in a variable', 'export const a = "Project";\n'],
    ['a template of no words', 'export const a = (b: string, c: string) => `${b} ${c}`;\n'],
    ['the commands of an svg path', 'export const a = <path d="M7 7 L17 17 M17 7 L7 17" />;\n'],
    ['a string of one-letter words', 'export const a = "x y z";\n'],
    ['a template of one word beside what it shows', 'export const a = (b: string) => `${b} unsaved`;\n'],
    ['marks between the tags of an element', 'export const F = () => <p>·</p>;\n'],
    ['a container and the white space round it', 'export const F = ({ a }: { a: string }) => (\n  <p>\n    {a}\n  </p>\n);\n'],
  ];
  for (const [title, code] of left) {
    it(`${title}`, () => {
      expect(wordsFound(code)).toEqual([]);
    });
  }

  it('in the catalogue files, in the guard and in sources outside the page', () => {
    const sentence = 'export const a = "Show changes";\n';
    expect(wordsFound(sentence)).toEqual([1]);
    for (const file of [...LEFT_BE, 'client/src/guard/rule.ts', 'client/vite.config.ts', 'client/build/stamp.ts']) {
      expect(wordsFound(sentence, file), file).toEqual([]);
    }
  });

  it('but not a file that only has a catalogue file’s name in a directory of its own', () => {
    expect(wordsFound('export const a = "Show changes";\n', 'client/src/console/words.ts')).toEqual([1]);
  });

  it('and cannot be switched off from the source it reads', () => {
    expect(wordsFound(`/* eslint-disable */\nexport const a = "Show changes";\n`)).toEqual([2]);
    expect(wordsFound(`// eslint-disable-next-line ${WORDS}\nexport const a = "Show changes";\n`)).toEqual([2]);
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
    for (const left of ['client/src/guard/page-sources.test.ts', 'client/src/testing.ts']) {
      expect(files, left).not.toContain(left);
    }
  });

  it('name no file of the words rule’s lists that is not a source, or that a list names twice', () => {
    const files = sources(ROOT).map((f) => f.slice(ROOT.length + 1));
    const listed = [...LEFT_BE, ...NOT_YET_MOVED.flatMap(([, names]) => names)];
    for (const name of listed) expect(files, name).toContain(name);
    expect(new Set(listed).size, 'a file named twice').toBe(listed.length);
  });
});

// The rules' configuration: the guard of defaults on every file, and the guard of words on the page's own sources but its
// guard, its catalogue and the files it leaves be. A file is read as the kind its extension says it is, so that a `.ts` source is not read as JSX.
function pageConfigs(): Linter.Config[] {
  return [
    {
      files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
      languageOptions: {
        parser: tseslint.parser as unknown as Linter.Parser,
        parserOptions: { ecmaFeatures: { jsx: true } },
      },
      linterOptions: { noInlineConfig: true },
      plugins: { wf: { rules: {
        'default-reason': defaultReason,
        'words-in-the-catalogue': wordsInTheCatalogue,
        'kept-text-fields': keptTextFields,
      } } },
      rules: { [RULE]: 'error' },
    },
    { files: ['client/src/**'], ignores: ['client/src/guard/**', ...LEFT_BE], rules: { [WORDS]: 'error' } },
    { files: ['client/src/**'], rules: { [DRAFTS]: 'error' } },
  ];
}

interface Scan {
  /// The places of the guard of defaults, with the sources that do not parse.
  defaults: string[];
  /// The places of the guard of words.
  words: string[];
  drafts: string[];
}

// Each problem names its file under `root` and the line it stands on. A file is read and parsed once for all rules.
function scan(root: string, files: string[]): Scan {
  const linter = new Linter({ configType: 'flat', cwd: root });
  const configs = pageConfigs();
  const found: Scan = { defaults: [], words: [], drafts: [] };
  for (const file of files) {
    const path = file.slice(root.length + 1);
    for (const m of linter.verify(readFileSync(file, 'utf8'), configs, { filename: path })) {
      if (m.fatal === true) found.defaults.push(`${path}:${m.line}: does not parse: ${m.message}`);
      else if (m.ruleId === RULE) found.defaults.push(`${path}:${m.line}: ${m.message}`);
      else if (m.ruleId === WORDS) found.words.push(`${path}:${m.line}: ${m.message}`);
      else if (m.ruleId === DRAFTS) found.drafts.push(`${path}:${m.line}: ${m.message}`);
    }
  }
  return found;
}

describe('the scan of the sources', () => {
  it('finds unkept single line, multiline and editable fields in shared parts', () => {
    const path = 'client/src/parts.tsx';
    const source = `function Fields({ type, other, editing, overrides }) {
  return <>
    <input />
    <input type="text" />
    <input type={type} />
    <textarea />
    <div contentEditable="plaintext-only" />
    <input type="checkbox" />
    <input type="password" />
    <div contentEditable={false} />
    <div {...{ contentEditable: true }} />
    <div {...{ ...{ contentEditable: "plaintext-only" } }} />
    <input type="checkbox" {...{ type: 'text' }} />
    <input type="password" {...other} />
    <input {...{ type: 'text' }} type="checkbox" />
    <input {...other} type="password" />
    <div {...{ contentEditable: true }} contentEditable={false} />
    <div {...(editing ? { contentEditable: true } : {})} />
    <div {...{ ...(!editing ? {} : { contentEditable: "plaintext-only" }) }} />
    <div {...(editing && { contentEditable: true })} />
    <div {...(editing ? { contentEditable: true } : {})} contentEditable={false} />
    <div {...(editing ? { contentEditable: false } : {})} />
    <input type="checkbox" {...(editing ? { type: 'text' } : {})} />
    <input type="checkbox" {...(editing ? { type: 'radio' } : {})} />
    <div {...(overrides ?? { contentEditable: true })} />
    <div {...(overrides || { contentEditable: true })} />
    <div {...(overrides ?? { contentEditable: true })} contentEditable={false} />
    <div {...(overrides || { contentEditable: true })} contentEditable={false} />
  </>;
}`;
    const problems = new Linter({ configType: 'flat', cwd: ROOT })
      .verify(source, pageConfigs(), { filename: path })
      .filter((problem) => problem.ruleId === DRAFTS)
      .map((problem) => `${path}:${problem.line}: ${problem.message}`);
    expect(problems).toEqual([3, 4, 5, 6, 7, 11, 12, 13, 14, 18, 19, 20, 23, 25, 26]
      .map((line) => `${path}:${line}: Use a draft field for text that the owner can edit`));
  });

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
      expect(scan(dir, files).defaults.map((f) => f.split(': ')[0])).toEqual([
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

// The scan of the page's sources, made by the first test that needs it and shared by the rest.
let scanned: Scan | null = null;
function pageScan(): Scan {
  scanned ??= scan(ROOT, sources(ROOT)); // default: made once, and every later read takes the scan the first made.
  return scanned;
}

describe('the page’s sources that are not tests', () => {
  // The scan parses every source of the page, so its time grows with the page's code and stretches when the runner is
  // busy with other jobs: 0.9 to 1.7 s on the fast workflow's runner, 2.3 s and 5.6 s on the full workflow's, where the
  // five seconds the other tests of the unit project are given made it fail. A test that has read every file ends, so
  // a minute, as the Rust tests and the browser project are given, costs nothing when it holds. Parsing is 0.50 to
  // 0.66 s of it, and a `Linter` and configuration shared by the files took as long as a new one for each. The second
  // and third rules run in the same pass, so a file is parsed once. This file is the page file of the nightly group
  // `page-sources` (`.config/nightly.toml`): it runs every night and before a merge where the change touches `client/`
  // or `wf-agents.toml`, which is all that can change what the scan finds, and the limit for a test new to the project
  // does not judge it.
  it('take no missing value or failure for another without saying why beside the code', { timeout: 60_000 }, () => {
    const found = pageScan().defaults;
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });

  it('say no words of the page outside its catalogue, but the files of other views not yet moved', { timeout: 60_000 }, () => {
    const found = pageScan().words.filter((place) => !UNMOVED.has(place.split(':')[0]));
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });

  it('keep in the list of files not yet moved only the files that still say words outside the catalogue', { timeout: 60_000 }, () => {
    const saying = new Set(pageScan().words.map((place) => place.split(':')[0]));
    const moved = [...UNMOVED].filter((file) => !saying.has(file));
    expect(moved, `moved, to be struck out of the list:\n${moved.join('\n')}`).toEqual([]);
  });

  it('keep text the owner edits in draft fields or in their settings form', { timeout: 60_000 }, () => {
    const found = pageScan().drafts;
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });
});
