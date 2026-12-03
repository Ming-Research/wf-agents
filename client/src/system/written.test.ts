// What `written.ts` takes of a TOML text: each key's value as written, over its lines where it is written so, and the
// reference for it is the TOML reader's own reading of the same text (`smol-toml`), of a small text and of this
// repository's `wf-agents.toml`, whose values the settings page's fixture takes by it.

import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';

import declarationFile from '../../../wf-agents.toml?raw';
import { writtenValue, writtenValues } from './written';

const SMALL = `# a comment
tree = "design/" # after the value
[files.guide]
path = "AGENTS.md"
[tests]
paths = [
  ":(glob)crates/**/tests/**", # inside
  "[not a header]",
]
text = '''
[tests]
not = "a key"
'''
[other]
paths = ["x"]
[[lock]]
command = "a # b"
"quoted.key" = { a = 1, b = [2, 3] }
`;

describe('the values of a TOML text as written', () => {
  it('keeps a value written over lines over them, and leaves out a comment after a value', () => {
    expect(writtenValue(SMALL, '', 'tree')).toBe('"design/"');
    expect(writtenValue(SMALL, 'tests', 'paths')).toBe(
      '[\n  ":(glob)crates/**/tests/**", # inside\n  "[not a header]",\n]',
    );
    expect(writtenValue(SMALL, 'lock', 'command')).toBe('"a # b"');
    expect(writtenValue(SMALL, 'lock', 'quoted.key')).toBe('{ a = 1, b = [2, 3] }');
  });

  it('takes a key of the table it stands in, and no table a string only looks like', () => {
    expect(writtenValue(SMALL, 'other', 'paths')).toBe('["x"]');
    expect(writtenValue(SMALL, 'tests', 'text')).toBe("'''\n[tests]\nnot = \"a key\"\n'''");
    expect(() => writtenValue(SMALL, 'tests', 'not')).toThrow('no key not in [tests]');
  });

  it('gives every value of the repository declaration as the TOML reader reads it', () => {
    const read = parse(declarationFile) as Record<string, unknown>;
    const found = writtenValues(declarationFile).filter((w) => w.table !== 'lock');
    expect(found.length).toBeGreaterThan(20);
    for (const { table, key, value } of found) {
      const at = table === '' ? read : table.split('.').reduce<Record<string, unknown>>((t, part) => t[part] as Record<string, unknown>, read);
      expect(parse(`v = ${value}`).v, `${table} ${key}`).toEqual(at[key]);
    }
  });
});
