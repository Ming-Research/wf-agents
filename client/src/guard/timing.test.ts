import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { Linter } from 'eslint';
import tseslint from 'typescript-eslint';
import { describe, it } from 'vitest';

import { defaultReason } from './default-reason';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..');
const files = execFileSync(
  'git',
  ['-C', ROOT, 'ls-files', '-z', '--', ...['ts', 'tsx', 'js', 'jsx', 'mjs', 'cjs'].map((e) => `:(glob)client/**/*.${e}`),
    ':(exclude,glob)client/**/*.test.ts', ':(exclude,glob)client/**/*.test.tsx', ':(exclude,glob)client/**/testing.ts', ':(exclude,glob)client/**/fixtures.ts'],
  { encoding: 'utf8' },
).split('\0').filter((n) => n !== '').map((n) => join(ROOT, n));
const name = (f: string) => (f.endsWith('x') ? 'source.tsx' : `source${f.slice(f.lastIndexOf('.'))}`);
const config: Linter.Config = {
  files: ['**/*.ts', '**/*.tsx', '**/*.js', '**/*.jsx', '**/*.mjs', '**/*.cjs'],
  languageOptions: { parser: tseslint.parser as unknown as Linter.Parser, parserOptions: { ecmaFeatures: { jsx: true } } },
  linterOptions: { noInlineConfig: true },
  plugins: { wf: { rules: { 'default-reason': defaultReason } } },
  rules: { 'wf/default-reason': 'error' },
};
const shared = new Linter({ configType: 'flat' });
const each = new Set<string>();

describe('timing', () => {
  for (const i of [1, 2, 3]) {
    it(`b whole as now ${i}`, () => {
      for (const f of files) new Linter({ configType: 'flat' }).verify(readFileSync(f, 'utf8'), [config], { filename: name(f) });
    });
    it(`c shared linter and config ${i}`, () => {
      for (const f of files) shared.verify(readFileSync(f, 'utf8'), [config], { filename: name(f) });
    });
    it(`a parse only ${i}`, () => {
      for (const f of files) {
        each.add(f);
        tseslint.parser.parseForESLint(readFileSync(f, 'utf8'), { filePath: name(f), ecmaFeatures: { jsx: true } } as never);
      }
    });
  }
});
