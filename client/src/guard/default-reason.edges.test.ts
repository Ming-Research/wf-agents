// Tests of the page's guard of defaults (`default-reason.ts`) at the edges of what it reads as a default, a failure that is
// dropped, and a reason. Each case takes its verdict from the language, not from the rule's own output: ESTree and
// ECMAScript say what `-1`, a template literal, `x['catch']` and a comment are, and the guard's own documents (`docs/testing.md`
// item 3 and the head of `default-reason.ts`) say a reason is a comment, and that a doc comment is not one, as it is
// not on the Rust side.

import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { Linter } from 'eslint';
import { parse } from 'smol-toml';
import tseslint from 'typescript-eslint';
import { describe, expect, it } from 'vitest';

import { defaultReason } from './default-reason';

const RULE = 'wf/default-reason';

// The lines of what the rule, and nothing else, finds in a source, or `fatal` where the source does not parse.
function lines(code: string, file = 'source.tsx'): (number | 'fatal')[] {
  const config: Linter.Config = {
    files: ['**/*.ts', '**/*.tsx'],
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
    .map((m) => (m.fatal === true ? 'fatal' : m.line));
}

// The same for a source that is plain script, read with ESLint's own parser.
function scriptLines(code: string, file: string): (number | 'fatal')[] {
  const config: Linter.Config = {
    files: ['**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
    languageOptions: { parserOptions: { ecmaFeatures: { jsx: true } } },
    linterOptions: { noInlineConfig: true },
    plugins: { wf: { rules: { 'default-reason': defaultReason } } },
    rules: { [RULE]: 'error' },
  };
  return new Linter({ configType: 'flat' })
    .verify(code, [config], { filename: file })
    .filter((m) => m.fatal === true || m.ruleId === RULE)
    .map((m) => (m.fatal === true ? 'fatal' : m.line));
}

const around = (statement: string): string => `function f(a: number | undefined, b: () => void) {\n  ${statement}\n}\n`;

// Of the statements, those the rule does not find on line 2, and those it finds anywhere.
const missed = (statements: string[]): string[] => statements.filter((s) => lines(around(s)).join() !== '2');
const flagged = (statements: string[]): string[] => statements.filter((s) => lines(around(s)).length !== 0);

describe('a default written with `||` is found whatever literal it is', () => {
  // ECMAScript has no negative number literal: `-1` is the operator `-` on `1`, a UnaryExpression; a template literal
  // without a substitution is a text, and `new Map()` is the empty collection that `[]` and `{}` stand for.
  it('a negative number, a template literal that has no substitution, an empty collection', () => {
    expect(
      missed([
        'const x = a || -1;',
        'const x = a || `none`;',
        'const x = [a] || new Map();',
        'const x = [a] || new Set();',
        'let y = a; y ||= -1;',
      ]),
    ).toEqual([]);
  });

  it('and leaves an `||` between two values that are not literals', () => {
    expect(flagged(['const x = a || b;', 'const x = a || b.length;', 'const x = a || f();', 'const x = a || true;'])).toEqual([]);
  });
});

describe('a failure that is dropped is found in each way a promise is handled', () => {
  it('a handler named, optional, awaited or given as the second argument of then', () => {
    expect(
      missed([
        'Promise.resolve().catch(console.error);',
        'Promise.resolve()?.catch(() => 0);',
        'Promise.resolve().catch?.(() => 0);',
        'void (async () => { await Promise.resolve().catch(() => undefined); })();',
        'Promise.resolve().then(undefined, () => 0);',
        "Promise.resolve()['catch'](() => 0);",
        "Promise.resolve()['then'](() => 1, () => 0);",
      ]),
    ).toEqual([]);
  });

  it('a handler that throws is a refusal, written as an arrow, a function or an async function', () => {
    expect(
      flagged([
        "Promise.resolve().catch(function () { throw new Error('x'); });",
        "Promise.resolve().catch(async () => { throw new Error('x'); });",
        "Promise.resolve()['catch']((e) => { throw e; });",
        'try { b(); } catch (e) { throw e; } finally { b(); }',
      ]),
    ).toEqual([]);
  });
});

describe('what counts as a reason, and what is only the text of one', () => {
  it('a block comment on the line counts, as one above it does', () => {
    expect(lines(around('const x = a ?? 0; /* default: none is no count */'))).toEqual([]);
  });

  it('a doc comment above does not count, as on the Rust side', () => {
    expect(lines(around('/** default: none is no count */\n  const x = a ?? 0;'))).toEqual([3]);
  });

  it('the text of a reason in a string, a template or the text of an element is not a comment', () => {
    expect(lines(around("const s = '// default: none is no count'; const x = a ?? 0;"))).toEqual([2]);
    expect(lines(around('const s = `// default: none is no count`; const x = a ?? 0;'))).toEqual([2]);
    const code = "export const F = ({ a }: { a?: string }) => <p>// default: none is no count{a ?? ''}</p>;\n";
    expect(lines(code)).toEqual([1]);
  });

  it('a comment among the attributes of a tag, above the attribute, counts', () => {
    const code = [
      'export function F({ a }: { a?: number }) {',
      '  return (',
      '    <input',
      '      // default: no count is zero',
      '      value={a ?? 0}',
      '    />',
      '  );',
      '}',
      '',
    ].join('\n');
    expect(lines(code)).toEqual([]);
  });

  it('a default in the attribute of a tag is found where no reason is given', () => {
    const code = 'export function F({ a }: { a?: number }) {\n  return <input value={a ?? 0} />;\n}\n';
    expect(lines(code)).toEqual([2]);
  });
});

describe('the scripts of the page that are not TypeScript', () => {
  it('are read by the rule as the sources are, and a default in one is found', () => {
    expect(scriptLines('const x = a ?? 0;\n', 'tool.mjs')).toEqual([1]);
    expect(scriptLines('// default: none is no count\nconst x = a ?? 0;\n', 'tool.js')).toEqual([]);
    expect(scriptLines('try { a(); } catch {}\n', 'tool.cjs')).toEqual([1]);
  });

  it('hold no default without its reason', () => {
    const root = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
    const declared = parse(readFileSync(join(root, 'wf-agents.toml'), 'utf8')) as { tests?: { paths?: string[] } };
    const paths = declared.tests?.paths ?? [];
    expect(paths.length, 'the declaration names the tests').toBeGreaterThan(0);
    const listed = execFileSync(
      'git',
      [
        '-C',
        root,
        'ls-files',
        '-z',
        '--',
        ':(glob)client/**/*.js',
        ':(glob)client/**/*.jsx',
        ':(glob)client/**/*.mjs',
        ':(glob)client/**/*.cjs',
        ...paths.map((p) => p.startsWith(':(') ? `:(exclude,${p.slice(2)}` : `:(exclude)${p}`),
      ],
      { encoding: 'utf8' },
    );
    const files = listed.split('\0').filter((f) => f !== '');
    const places: string[] = [];
    for (const file of files) {
      for (const at of scriptLines(readFileSync(join(root, file), 'utf8'), file)) places.push(`${file}:${at}`);
    }
    expect(places, `${files.length} scripts read`).toEqual([]);
  });
});
