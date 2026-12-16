// Tests of the reader the page's guard rules stand on (`syntax-tree.ts` and `jsx-entities.ts`). Each verdict comes from the
// language and not from the reader's own output: ECMAScript says where a comment is and which characters end a line,
// JSX and the HTML 4.01 list of entities say what an entity stands for, and TypeScript's grammar says what `<T>x` is in a
// `.ts` source and in a `.tsx` one.

import type { SourceFile } from 'typescript';
import { describe, expect, it } from 'vitest';

import { defaultReason } from './default-reason';
import { ENTITIES, decodeJsxText } from './jsx-entities';
import { check, firstParseError, Source } from './syntax-tree';

const LINE_SEPARATOR = String.fromCharCode(0x2028);
const PARAGRAPH_SEPARATOR = String.fromCharCode(0x2029);

// The comments of a source: their text, and the lines they start on and end on.
function commentsOf(code: string, file = 'source.tsx'): { value: string; from: number; to: number }[] {
  const source = new Source(file, code);
  expect(source.unreadable, 'the source parses').toBeUndefined();
  source.walk([]);
  return source.comments().map((c) => ({ value: c.value, from: c.startLine, to: c.endLine }));
}

const values = (code: string, file = 'source.tsx'): string[] => commentsOf(code, file).map((c) => c.value);

describe('the comments of a source are the `//` and `/*` outside a string, a template, a regular expression and the text of an element', () => {
  it('a line comment and a block comment, with the lines they stand on', () => {
    expect(commentsOf('a(); // one\n/* two\n three */ b();\n')).toEqual([
      { value: ' one', from: 1, to: 1 },
      { value: ' two\n three ', from: 2, to: 3 },
    ]);
  });

  it('a line comment on the last line, with no end of line after it', () => {
    expect(values('a(); // last')).toEqual([' last']);
  });

  it('not in a string', () => {
    expect(values("const a = '// no'; const b = \"/* no */\";\n")).toEqual([]);
  });

  it('not in the parts of a template, but in a substitution of one', () => {
    expect(values('const a = `// no ${b} /* no */ ${c} // no`;\n')).toEqual([]);
    expect(values('const a = `x ${b /* yes */} y`;\n')).toEqual([' yes ']);
    expect(values('const a = `// no`;\n')).toEqual([]);
  });

  it('not in a regular expression, but after a division', () => {
    expect(values('const r = /\\/\\/ [/*]/;\n')).toEqual([]);
    expect(values('const d = a / b; // yes\n')).toEqual([' yes']);
  });

  it('not in the text of an element or the string of an attribute', () => {
    expect(values('const e = <p>\n  // not\n /* not */</p>;\n')).toEqual([]);
    expect(values('const e = <a href="http://x.example/*" />;\n')).toEqual([]);
    // A separator inside JSX is text. A trivia scan starting at the separator can skip the slashes that follow it.
    const separator = '='.repeat(7);
    expect(values(`const e = <p>\n${separator}\n// still text\n</p>; // yes\n`)).toEqual([' yes']);
  });

  it('in an element, between its attributes and in a container', () => {
    expect(values('const e = <a\n  // yes\n  b={1}>{/* yes too */}</a>;\n')).toEqual([' yes', ' yes too ']);
  });

  it('a comment in a comment is its text', () => {
    expect(values('/* // */ a();\n')).toEqual([' // ']);
    expect(values('// /*\na();\n')).toEqual([' /*']);
  });

  it('after the first line of a script that begins with `#!`', () => {
    expect(values('#!/usr/bin/env node\n// yes\n', 'script.mjs')).toEqual([' yes']);
  });

  it('reads a shebang and the comments that follow a UTF-8 BOM', () => {
    const bom = String.fromCharCode(0xfeff);
    const code = `${bom}#!/usr/bin/env node // shebang\n// default: none is an empty value\nconst x = value ?? '';\nconst y = other ?? '';\n`;
    expect(values(code, 'script.mjs')).toEqual([' default: none is an empty value']);
    const checked = check('script.mjs', code, [defaultReason]);
    expect(checked.findings[0].map((f) => f.line)).toEqual([4]);
    expect(new Source('script.mjs', bom + code).unreadable?.line).toBe(1);
  });

  it('a line comment ends at each character that ends a line in ECMAScript', () => {
    for (const end of ['\n', '\r', '\r\n', LINE_SEPARATOR, PARAGRAPH_SEPARATOR]) {
      expect(commentsOf(`// one${end}// two${end}`), JSON.stringify(end)).toEqual([
        { value: ' one', from: 1, to: 1 },
        { value: ' two', from: 2, to: 2 },
      ]);
    }
  });

  it('are read after the walk and not before it', () => {
    expect(() => new Source('source.ts', '// a\n').comments()).toThrow('after its walk');
  });
});

describe('a line is counted as ECMAScript counts it', () => {
  it('a line terminator in a comment or a string moves a finding to the next line', () => {
    for (const end of [LINE_SEPARATOR, PARAGRAPH_SEPARATOR, '\r', '\r\n', '\n']) {
      const checked = check('source.ts', `// one${end}const x = (1 as number | undefined) ?? 0;\n`, [defaultReason]);
      expect(checked.findings[0].map((f) => f.line), JSON.stringify(end)).toEqual([2]);
    }
    for (const end of [LINE_SEPARATOR, PARAGRAPH_SEPARATOR]) {
      const checked = check('source.ts', `const text = "one${end}two"; const x = value ?? 0;\n`, [defaultReason]);
      expect(checked.unreadable).toBeUndefined();
      expect(checked.findings[0].map((f) => f.line), JSON.stringify(end)).toEqual([2]);
    }
  });
});

describe('a source is read as the kind its extension says it is', () => {
  it('an angle-bracket assertion is one in a `.ts` source and an unclosed element in a `.tsx` one', () => {
    const code = 'const a = 1 as number | undefined;\nconst b = <number>a;\n';
    expect(new Source('source.ts', code).unreadable).toBeUndefined();
    expect(new Source('source.tsx', code).unreadable).toBeDefined();
  });

  it('an element is one in a `.tsx`, a `.jsx`, a `.js` and a `.mjs` source and no expression in a `.ts` one', () => {
    const code = 'export const e = <p>text</p>;\n';
    for (const file of ['source.tsx', 'source.jsx', 'source.js', 'source.mjs', 'source.cjs']) {
      expect(new Source(file, code).unreadable, file).toBeUndefined();
    }
    expect(new Source('source.ts', code).unreadable?.line).toBe(1);
  });

  it('a source of any other kind is refused', () => {
    expect(() => new Source('source.json', '{}')).toThrow('reads no source of this kind');
  });
});

describe('a source that does not parse is given back with the line of the first error', () => {
  it('on the line the error stands on', () => {
    for (const file of ['source.ts', 'source.tsx', 'source.jsx', 'source.js', 'source.mjs', 'source.cjs']) {
      const found = new Source(file, 'const a = 1;\nconst x = ;\n').unreadable;
      expect(found?.line, file).toBe(2);
      expect(found?.message, file).toBe('Expression expected.');
    }
  });

  it('and no rule runs on it', () => {
    const checked = check('source.tsx', 'const x = ?? 0;\n', [defaultReason]);
    expect(checked.unreadable?.line).toBe(1);
    expect(checked.findings).toEqual([[]]);
  });

  it('a source that parses has none', () => {
    expect(new Source('source.tsx', 'export const a = 1;\n').unreadable).toBeUndefined();
  });

  it('leaves a duplicate switch default to the checks that apply grammar rules', () => {
    const code = 'switch (1) { default: break; default: break; }\n';
    expect(check('source.ts', code, [defaultReason]).unreadable).toBeUndefined();
  });

  it('the guard stops where TypeScript does not list the errors as it did', () => {
    expect(() => firstParseError({} as SourceFile)).toThrow('parseDiagnostics');
  });
});

describe('the entities of JSX are decoded as JSX reads them', () => {
  it('the list holds the 253 names of XHTML 1.0, the 252 of HTML 4.01 and `apos`', () => {
    expect(ENTITIES.size).toBe(253);
  });

  it('a name stands for its character', () => {
    expect(decodeJsxText('&nbsp;')).toBe(String.fromCharCode(0xa0));
    expect(decodeJsxText('&middot;&eacute;&times;&divide;&yuml;')).toBe('·é×÷ÿ');
    expect(decodeJsxText('&quot;&amp;&apos;&lt;&gt;')).toBe('"&\'<>');
    expect(decodeJsxText('&alpha;&Omega;&euro;&hellip;&rarr;&hearts;')).toBe('αΩ€…→♥');
    expect(decodeJsxText('&OElig;&fnof;&circ;&thetasym;&lang;&rang;&loz;')).toBe('Œƒˆϑ〈〉◊');
  });

  it('a number stands for its character, in decimal and in hexadecimal', () => {
    expect(decodeJsxText('&#183;&#xB7;&#xb7;')).toBe('···');
    expect(decodeJsxText('&#112;&#x1F600;')).toBe('p\u{1f600}');
  });

  it('a name that is not in the list, and a number past U+10FFFF, stay as written', () => {
    expect(decodeJsxText('&nosuch; &#1114112; & &amp')).toBe('&nosuch; &#1114112; & &amp');
  });

  it('is done once', () => {
    expect(decodeJsxText('&amp;lt;')).toBe('&lt;');
  });
});
