// The guard of the page's sources: what the page's code is read for as text, not for what it does. Its rules read every
// source the project's declaration does not name as tests, in one walk of the syntax tree TypeScript itself gives each
// source (`syntax-tree.ts`), so that each file is parsed once:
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
// The rules read the tree and nothing else, so a comment such as `/* eslint-disable */` cannot hide a place from them.
// Which files are tests is the declaration's `[tests].paths` of `wf-agents.toml`, read here and handed to `git ls-files`
// as the engine reads it, never a list kept beside it. A declaration or a listing that cannot be read, a source that
// TypeScript's parser finds an error in and no source at all stop the guard. Each rule has its own tests of what it finds
// and its own test of the page; the scan the page's tests read is made once, by the first of them that runs, in this one
// file's process.

import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import { parse } from 'smol-toml';
import { describe, expect, it } from 'vitest';

import { defaultReason } from './default-reason';
import { keptTextFields } from './kept-text-fields';
import { check, type MakeRule } from './syntax-tree';
import { wordsInTheCatalogue } from './words-in-the-catalogue';

const RULE = 'wf/default-reason';
const WORDS = 'wf/words-in-the-catalogue';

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

interface Problem {
  line: number;
  fatal: boolean;
  message: string;
}

// What the rule, and nothing else, finds in a source: the lines of its reports, or the failure to read it.
function problems(code: string, file = 'source.tsx'): Problem[] {
  const checked = check(file, code, [defaultReason]);
  if (checked.unreadable !== undefined) {
    return [{ line: checked.unreadable.line, fatal: true, message: checked.unreadable.message }];
  }
  return checked.findings[0].map((f) => ({ line: f.line, fatal: false, message: f.message }));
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
  const cases: [string, string, boolean][] = [
    ['// default: none is no count', '', true],
    ['// default: none is no count\n  // and the caller says so', '', true],
    ['// the caller says so\n  // default: none is no count', '', true],
    ['// default: none is no count', '\n', false],
    ['// default: none is no count\n  const k = 1;', '', false],
    ['// default:', '', false],
    ['// default:   ', '', false],
    ['// the caller says so', '', false],
    ['// Default: none is no count', '', false],
    ['const k = 1; // default: none is no count', '', false],
  ];
  for (const [comment, between, passes] of cases) {
    it(`${JSON.stringify(comment)} then ${JSON.stringify(between)} ${passes ? 'passes' : 'is found'}`, () => {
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

describe('the rule of defaults distinguishes comment markers from literal text', () => {
  // ECMAScript's lexical grammar and JSX Strings say which of these slashes start comments.
  it('reports a default beside each marker written inside a literal', () => {
    const code = [
      'const a = "// default: string"; const first = value ?? 0;',
      "const b = '/* default: string */'; const second = value ?? 0;",
      'const c = /[// default: regex]/; const third = value ?? 0;',
      'const d = <p>// default: JSX text</p>; const fourth = value ?? 0;',
      'const e = <p title="/* default: JSX attribute */" />; const fifth = value ?? 0;',
      'const f = `head ${`middle ${1} // default: nested template`} tail`; const sixth = value ?? 0;',
    ].join('\n');
    expect(problems(code).map(({ line, fatal }) => [line, fatal])).toEqual(
      [1, 2, 3, 4, 5, 6].map((line) => [line, false]),
    );
  });

  it('accepts real reasons in a template substitution and after a regular expression', () => {
    const code = [
      'const a = `// default: text ${value ?? 0 /* default: zero means none */} /* template tail */`;',
      'const b = /[/* default: regex]/; const second = value ?? 0; // default: zero means none',
      'const third = value ?? 0;',
    ].join('\n');
    expect(problems(code).map(({ line, fatal }) => [line, fatal])).toEqual([[3, false]]);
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

// The lines the guard of words finds in a source, as the page's scan applies it, or `fatal` where it does not parse.
function wordsFound(code: string, file = 'client/src/view.tsx'): (number | 'fatal')[] {
  const checked = check(file, code, rulesFor(file).words ? [wordsInTheCatalogue] : []);
  if (checked.unreadable !== undefined) return ['fatal'];
  return checked.findings.flatMap((found) => found.map((f) => f.line));
}

describe('the rule of words handles escapes in JSX and templates', () => {
  it('leaves an unknown reference spelled like a JavaScript object property as written', () => {
    // JSX takes named references from HTML 4. `constructor` is absent, so the attribute contains one word.
    expect(wordsFound('const e = <p label="Show&constructor;changes" />;\n')).toEqual([]);
  });

  it('reads an invalid hexadecimal escape as raw text in only its own tagged template part', () => {
    // ECMAScript TV is undefined for the part containing the invalid escape. The valid tail still cooks its space.
    const code = [
      'const a = tag`Show\\x20changes\\x`;',
      'const b = tag`Show\\x${value}\\x20changes`;',
    ].join('\n');
    expect(wordsFound(code)).toEqual([2]);
  });

  it('cooks a tagged template with an escaped backslash before x', () => {
    // ECMAScript TV sees a backslash escape, then an ordinary x. The hexadecimal space still separates the words.
    expect(wordsFound('const a = tag`Show\\x20changes\\\\x`;\n')).toEqual([1]);
  });

  it('uses raw text for tagged parts with invalid decimal and braced Unicode escapes', () => {
    // ECMAScript TV is undefined for the entire part, including the part's otherwise valid space escape.
    const code = [
      'const a = tag`Show\\x20changes\\8`;',
      'const b = tag`Show${value}\\x20changes\\u{110000}`;',
    ].join('\n');
    expect(wordsFound(code)).toEqual([]);
  });
});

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
    ['a sentence with a comma', 'export const a = "Show the changes, now";\n'],
    ['a sentence whose last part only has a generic family in it', 'export const a = "Show changes, monospace is shown";\n'],
    ['a sentence that only starts like a CSS function call', 'export const a = "calc(1px) is shown";\n'],
    ['a sentence with braces and no declaration', 'export const a = "Show {changes} now";\n'],
    ['a sentence in the argument of a call that reads no CSS', 'export const a = (el: Element) => el.append("Show changes");\n'],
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
    ['the path data of an svg path, with commands that touch', 'export const a = <path d="M1 2h3Zm4 5h8Zm0 5h8Z" />;\n'],
    ['a list of fonts that ends in a generic family', `export const a = '-apple-system, "Segoe UI", Helvetica, sans-serif';\nexport const b = 'ui-monospace, SF Mono, monospace';\n`],
    ['a value of CSS function calls', "export const a = (x: number) => `translate(${x}px, 2px) scale(2)`;\nexport const b = 'calc(100% + var(--gap, 0px))';\n"],
    ['the text of a CSS rule', 'export const a = (c: string) => `.line { stroke: ${c}; }`;\n'],
    ['the argument of a call that reads CSS', "export const a = (el: Element) => [el.querySelectorAll('table.works > thead th'), el.closest('div > p span'), window.matchMedia('(prefers-color-scheme: dark)')];\n"],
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

// The edges of what the rule leaves be: it leaves be only what the browser reads and no one does, so a place that is only
// shaped like one of those is still a text of the page, and a text that is one stays left be in every way CSS writes it.
// The reference is CSS itself (a declaration needs no `;` after the last one of a block; a media query or a selector is the
// same text in a template or after an optional call) and the header of the rule, which names each shape it leaves be.
describe('the rule of words at the edges of what it leaves be', () => {
  const found: [string, string][] = [
    ['a sentence in the parentheses of one call that is no CSS function', 'export const a = "note(Show the changes now)";\n'],
    ['a sentence before the text of a CSS rule', 'export const a = "Show the changes now { stroke: red; }";\n'],
    ['a sentence after the text of a CSS rule', 'export const a = ".line { stroke: red; } Show the changes now";\n'],
    ['the second argument of querySelector', "export const a = (el: Element & { querySelector(a: string, b: string): void }) => el.querySelector('a > b', 'Show changes');\n"],
    ['a list of fonts in a title', 'export const F = () => <p title="Courier, monospace" />;\n'],
    ['a CSS call in an aria-label', 'export const F = () => <p aria-label="calc(1px)" />;\n'],
    ['a sentence with a colon before the text of a CSS rule', 'export const a = "Note: show the changes now { stroke: red; }";\n'],
    ['a sentence in a call that is no CSS function, inside a CSS call', 'export const a = "calc(note(Show the changes now))";\n'],
    ['a sentence with a comma before the text of a CSS rule', 'export const a = "Show the changes, now { stroke: red; }";\n'],
    ['a sentence after a CSS call', 'export const a = "calc(1px) then show the changes";\n'],
    ['a sentence with a brace that is never closed', 'export const a = "Show {the changes now";\n'],
    ['a sentence beside a selector in a list of selectors', 'export const a = ".a, Show the changes now { stroke: red; }";\n'],
  ];
  for (const [title, code] of found) {
    it(`finds ${title}`, () => {
      expect(wordsFound(code)).toEqual([1]);
    });
  }

  const left: [string, string][] = [
    ['the text of a CSS rule whose last declaration has no semicolon', "export const a = '.line { stroke: red }';\n"],
    ['the text of a CSS rule of several lines in a template', 'export const a = (c: string) => `\n  .line {\n    stroke: ${c};\n    fill: none\n  }\n`;\n'],
    ['the text of a rule inside a media rule', "export const a = '@media (min-width: 1px) { .a { b: c; } }';\n"],
    ['a list of fonts over two lines', 'export const a = `"Helvetica Neue", Arial,\n  sans-serif`;\n'],
    ['a list of fonts whose generic family is written in capitals', "export const a = 'Courier New, MONOSPACE';\n"],
    ['a CSS call with words among its arguments', "export const a = 'color-mix(in srgb, var(--a) 40%, transparent)';\n"],
    ['a CSS call nested in CSS calls', "export const a = 'rotate(calc(var(--a) * 1deg)) translate(1px, 2px)';\n"],
    ['the media query of a template in matchMedia', 'export const a = (n: number) => window.matchMedia(`(max-width: ${n}px) and (hover: none)`);\n'],
    ['the selector of an optional call', "export const a = (el: Element | null) => el?.closest('div > p span');\n"],
    ['the selector of a call in a chain', "export const a = (el: Element) => el.parentElement?.querySelectorAll('table.works > thead th');\n"],
    ['path data written as a template', 'export const a = (x: number, y: number) => <path d={`M${x} ${y} L1 2 Z`} />;\n'],
    ['a CSS call whose name has capitals', "export const a = 'rotate(2deg) translateX(1px)';\n"],
    ['the text of a CSS rule whose selector has a combinator and a pseudo-class', "export const a = 'table.works > thead th:first-child { top: 0 }';\n"],
    ['the text of two CSS rules', "export const a = '.a { b: c } .d > e { f: g; h: i }';\n"],
    ['the text of rules of a keyframes rule', "export const a = '@keyframes spin { from { opacity: 0 } to { opacity: 1 } }';\n"],
    ['the text of a rule with a root, a custom property and a list of selectors', "export const a = ':root { --gap: 1px; } .a:not(.b) > c::before, [data-x=\"a b\"] { top: 0 }';\n"],
    ['a CSS call with a quoted text and a call inside a call', "export const a = 'var(--a, calc(1px + 2px)) url(\"a b c\") rgb(0 0 0 / 50%)';\n"],
    ['the text of a rule whose selector list is of bare names', "export const a = 'h1, h2 { top: 0 }';\n"],
  ];
  for (const [title, code] of left) {
    it(`leaves be ${title}`, () => {
      expect(wordsFound(code)).toEqual([]);
    });
  }
});

// What the language and JSX say a text is, where ESLint's tree and TypeScript's differ: parentheses are a node of
// TypeScript's, the entities of an element's text and an attribute's string are decoded by JSX and not in a string of the
// code, and a private name is no other name. Each verdict is from ECMAScript, JSX and the HTML 4.01 list of entities.
describe('the rule of words reads a text as the language and JSX say it is', () => {
  const found: [string, string, number[]][] = [
    ['a sentence in parentheses', 'export const a = ("Show changes");\n', [1]],
    ['a string statement after code, which is no directive', 'export const a = 1;\n"two words";\n', [2]],
    ['a parenthesized string statement, which is no directive', '("two words");\nexport const a = 1;\n', [1]],
    ['a string statement after code in a function, which is no directive', 'export function f() {\n  const a = 1;\n  "two words";\n  return a;\n}\n', [3]],
    ['one word and a no-break space in an attribute, which make two', 'export const F = () => <T label="Show&nbsp;changes" />;\n', [1]],
    ['a letter given by an entity in an element', 'export const F = () => <p>&eacute;</p>;\n', [1]],
    ['words round an entity in an element', 'export const F = () => <p>Show &amp; tell</p>;\n', [1]],
    ['a name that is no entity of JSX, which is text', 'export const F = () => <p>&nosuch;</p>;\n', [1]],
    ['a sentence as the argument of a private method, which is no `closest`', 'export class C {\n  #closest(s: string): void { void s; }\n  run(): void {\n    this.#closest("Show the changes");\n  }\n}\n', [4]],
  ];
  for (const [title, code, expected] of found) {
    it(`finds ${title}`, () => {
      expect(wordsFound(code)).toEqual(expected);
    });
  }

  const left: [string, string][] = [
    ['a case in parentheses', 'export const f = (x: string) => { switch (x) { case ("two words"): return 1; default: return 0; } };\n'],
    ['an operand of a comparison in parentheses', 'export const f = (x: string) => x === ("two words");\n'],
    ['the argument of a call that reads CSS, in parentheses', 'export const a = (el: Element) => el.closest(("a > b"));\n'],
    ['a CSS callee in parentheses', 'export const a = (el: Element) => (el.closest)("main section");\n'],
    ['a CSS callee named by an identifier in brackets', 'export const a = (el: Element, closest: "closest") => el[closest]("main section");\n'],
    ['a directive at the start of a function', 'export function f() {\n  "two words";\n  return 1;\n}\n'],
    ['a directive at the start of a static block', 'export class C {\n  static { "two words"; }\n}\n'],
    ['a no-break space in an element', 'export const F = () => <p>&nbsp;</p>;\n'],
    ['a middle dot, by name and by number, in an element', 'export const F = () => <p>&middot;&#183;&#xB7;</p>;\n'],
    ['an entity in a string of the code, which is not decoded', 'export const a = "Show&nbsp;changes";\n'],
    ['the names of a class’s field and method that hold words', 'export class C {\n  "two words" = 1;\n  "more words"(): void {}\n}\n'],
    ['the names of abstract members and auto-accessors', 'export abstract class C {\n  abstract "two words": string;\n  abstract "more words"(): void;\n  accessor "hidden words" = 1;\n}\n'],
    ['a key of a pattern that holds words', 'export const f = ({ "two words": a }: Record<string, number>) => a;\n'],
  ];
  for (const [title, code] of left) {
    it(`leaves be ${title}`, () => {
      expect(wordsFound(code)).toEqual([]);
    });
  }

  it('checks the text of a call outside a parenthesized optional chain', () => {
    expect(wordsFound('const a = (el?.closest)?.("main section");\n')).toEqual([1]);
    expect(wordsFound('const a = ((el?.[closest]))("main section");\n')).toEqual([1]);
    expect(wordsFound('const a = el?.closest("main section");\n')).toEqual([]);
    expect(wordsFound('const a = el?.[closest]?.("main section");\n')).toEqual([]);
  });
});

describe('the rule of text fields reads the entities of an attribute as JSX does', () => {
  const draftLines = (code: string): number[] => check('client/src/parts.tsx', code, [keptTextFields]).findings[0].map((f) => f.line);

  it('an input of type "&#112;assword" is a secret and an element of contentEditable "&#102;alse" is not editable', () => {
    expect(draftLines('export const F = () => <input type="&#112;assword" />;\n')).toEqual([]);
    expect(draftLines('export const F = () => <div contentEditable="&#102;alse" />;\n')).toEqual([]);
  });

  it('an input of type "&#116;ext" takes text', () => {
    expect(draftLines('export const F = () => <input type="&#116;ext" />;\n')).toEqual([1]);
  });

  it('a string in a container is no entity, so "&#102;alse" there is editable', () => {
    expect(draftLines('export const F = () => <div contentEditable={"&#102;alse"} />;\n')).toEqual([1]);
  });

  it('an element with no value for contentEditable is editable, and a self-closing one is read as an opening one', () => {
    expect(draftLines('export const F = () => <div contentEditable />;\n')).toEqual([1]);
    expect(draftLines('export const F = () => <div contentEditable>x</div>;\n')).toEqual([1]);
  });

  it('a member of an object given by a name, a method or a text key is read as one named so', () => {
    expect(draftLines("export const F = (type: string) => <input {...{ type }} />;\n")).toEqual([1]);
    expect(draftLines("export const F = () => <input {...{ 'type': 'checkbox' }} />;\n")).toEqual([]);
    expect(draftLines("export const F = () => <input {...{ ['type']: 'checkbox' }} />;\n")).toEqual([]);
    expect(draftLines("export const F = (k: string) => <input type=\"checkbox\" {...{ [k]: 'text' }} />;\n")).toEqual([1]);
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

  it('name no file of the words rule’s list that is not a source, or that the list names twice', () => {
    const files = sources(ROOT).map((f) => f.slice(ROOT.length + 1));
    for (const name of LEFT_BE) expect(files, name).toContain(name);
    expect(new Set(LEFT_BE).size, 'a file named twice').toBe(LEFT_BE.length);
  });
});

// The rules that apply to a source: the guard of defaults on every file, and the guard of words on the page's own sources
// but its guard, its catalogue and the files it leaves be. A file is read as the kind its extension says it is, so that a
// `.ts` source is not read as JSX.
function rulesFor(path: string): { words: boolean; drafts: boolean } {
  const page = path.startsWith('client/src/');
  return { words: page && !path.startsWith('client/src/guard/') && !LEFT_BE.includes(path), drafts: page };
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
  const found: Scan = { defaults: [], words: [], drafts: [] };
  for (const file of files) {
    const path = file.slice(root.length + 1);
    const applies = rulesFor(path);
    const makers: MakeRule[] = [defaultReason];
    const into = [found.defaults];
    if (applies.words) {
      makers.push(wordsInTheCatalogue);
      into.push(found.words);
    }
    if (applies.drafts) {
      makers.push(keptTextFields);
      into.push(found.drafts);
    }
    const checked = check(path, readFileSync(file, 'utf8'), makers);
    if (checked.unreadable !== undefined) {
      found.defaults.push(`${path}:${checked.unreadable.line}: does not parse: ${checked.unreadable.message}`);
      continue;
    }
    checked.findings.forEach((list, i) => {
      for (const f of list) into[i].push(`${path}:${f.line}: ${f.message}`);
    });
  }
  return found;
}

describe('the scan of the sources', () => {
  function scanExamples(sources: Record<string, string>): Scan {
    const dir = mkdtempSync(join(tmpdir(), 'page-sources-'));
    try {
      const files = Object.entries(sources).map(([name, code]) => {
        const file = join(dir, name);
        mkdirSync(dirname(file), { recursive: true });
        writeFileSync(file, code);
        return file;
      });
      return scan(dir, files);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  }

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
    const problems = scanExamples({ [path]: source }).drafts;
    expect(problems).toEqual([3, 4, 5, 6, 7, 11, 12, 13, 14, 18, 19, 20, 23, 25, 26]
      .map((line) => `${path}:${line}: Use a draft field for text that the owner can edit`));
  });

  it('lets the Settings view take text through `FormInput` alone, and no other view use it', () => {
    const controls = `export function FormInput({ onText, ...props }) {
  return <input {...props} onChange={(e) => onText(e.target.value)} />;
}
export const Other = () => <input onChange={(e) => onText(e.target.value)} />;
`;
    const found = scanExamples({
      'client/src/system/settings/controls.tsx': controls,
      'client/src/system/settings/Section.tsx':
        'export const S = () => <FormInput onText={set} />;\nexport const T = () => <input onChange={(e) => set(e.target.value)} />;\n',
      'client/src/parts.tsx': 'export const P = () => <FormInput onText={set} />;\n',
    }).drafts;
    expect(found).toEqual([
      'client/src/system/settings/controls.tsx:4: Use `FormInput` for text of the Settings view',
      'client/src/system/settings/Section.tsx:2: Use `FormInput` for text of the Settings view',
      'client/src/parts.tsx:1: `FormInput` is the input of the Settings view, whose form keeps its text: use a draft field here',
    ]);
  });

  it('gives the path and line of text outside the catalogue', () => {
    const found = scanExamples({ 'client/src/heading.tsx': 'export const title = (\n  <h1>Show changes</h1>\n);\n' });
    expect(found.words).toEqual([
      'client/src/heading.tsx:2: the page says its own words from the catalogue (`works/words.ts`, `words.ts`): move this text there and use it here',
    ]);
  });

  it('gives the path and line of a parser error in the defaults results', () => {
    const found = scanExamples({ 'client/src/broken.ts': 'const a = 1;\nconst x = ;\n' });
    expect(found.defaults).toEqual(['client/src/broken.ts:2: does not parse: Expression expected.']);
  });

  it('reads each file as its kind and gives the path and line of each place', () => {
    const found = scanExamples({
      // An angle-bracket assertion parses in a `.ts` source and not in a JSX one.
      'assertion.ts': 'const a = 1 as number | undefined;\nconst b = <number>a;\nconst x = a ?? 0;\n',
      'view.tsx': 'export const F = ({ a }: { a?: string }) => (\n  <p>{a ?? ""}</p>\n);\n',
      'script.mjs': "const a = process.argv[2];\nconst x = a || 'none';\n",
      'clean.ts': 'export const k = 1;\n',
      'last.js': 'const a = process.argv[2];\nconst x = a ?? 0;\n',
    });
    expect(found.defaults.map((f) => f.split(': ')[0])).toEqual([
      'assertion.ts:3',
      'view.tsx:2',
      'script.mjs:2',
      'last.js:2',
    ]);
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
  // busy with other jobs, and the full workflow's runner is busier than the fast one's: a limit of five seconds, as the
  // other tests of the unit project are given, failed it there. A test that has read every file ends, so a minute, as the
  // Rust tests and the browser project are given, costs nothing when it holds. The three rules run in one walk of one parse
  // of each file. The fast workflow measured 0.95 s cold (`research/page-guard-by-syntax-tree.md`). This file belongs to
  // the nightly group `page-sources` (`.config/nightly.toml`). It runs every week and before a merge where the change
  // touches `client/` or `wf-agents.toml`, which hold all the inputs to the scan. The group's own schedule applies.
  it('take no missing value or failure for another without saying why beside the code', { timeout: 60_000 }, () => {
    const found = pageScan().defaults;
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });

  it('say no words of the page outside its catalogue', { timeout: 60_000 }, () => {
    const found = pageScan().words;
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });

  it('keep text the owner edits in draft fields or in their settings form', { timeout: 60_000 }, () => {
    const found = pageScan().drafts;
    expect(found, `${found.length} places:\n${found.join('\n')}`).toEqual([]);
  });
});
