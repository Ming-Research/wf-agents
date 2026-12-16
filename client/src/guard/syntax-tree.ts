// The reader of the page's guard (`page-sources.test.ts` runs the rules of this directory through it): a source is parsed
// once by TypeScript itself, and its three rules (`default-reason.ts`, `words-in-the-catalogue.ts`,
// `kept-text-fields.ts`) look at TypeScript's own syntax tree in one walk, with no ESLint between them. What the rules
// need besides the tree is here: the line of a position and the comments, which
// TypeScript's tree does not list.
//
// Comments are found as every `//` and `/*` that lies outside the tokens that may hold one and are no comment: a
// string, the parts of a template, a regular expression and the text of a JSX element (a line comment ends at `\n`, `\r`,
// U+2028 or U+2029, as ECMAScript says; TypeScript breaks lines at the same characters, so a line number is the same
// wherever it is taken). They are found when the walk has noted those tokens, at its end.

import ts from 'typescript';

export interface Finding {
  /// The line the finding stands on, from one.
  line: number;
  /// The offset in the text that orders the findings of one rule.
  pos: number;
  message: string;
}

export interface Comment {
  /// The text between `//` and the end of the line, or between `/*` and `*/`.
  value: string;
  start: number;
  end: number;
  startLine: number;
  endLine: number;
}

/// Looks at one node of the walk.
export type Visitor = (node: ts.Node) => void;

export interface Rule {
  visit: Visitor;
  /// The findings, after the walk has ended.
  finish(): Finding[];
}

export type MakeRule = (source: Source) => Rule;

export interface Checked {
  /// The first error TypeScript's parser gave, or nothing where the source parses; no rule has then run.
  unreadable: Finding | undefined;
  /// The findings of each rule, in the order the rules were given, each by its place in the text.
  findings: Finding[][];
}

const SCRIPT_KINDS = new Map<string, ts.ScriptKind>([
  ['ts', ts.ScriptKind.TS],
  ['mts', ts.ScriptKind.TS],
  ['cts', ts.ScriptKind.TS],
  ['tsx', ts.ScriptKind.TSX],
  ['js', ts.ScriptKind.JS],
  ['mjs', ts.ScriptKind.JS],
  ['cjs', ts.ScriptKind.JS],
  ['jsx', ts.ScriptKind.JSX],
]);

/// The kind a source is read as, by its extension: a `.ts` source takes `<T>x` as an assertion and a `.tsx` one as an element.
function scriptKindOf(path: string): ts.ScriptKind {
  const kind = SCRIPT_KINDS.get(path.slice(path.lastIndexOf('.') + 1));
  if (kind === undefined) throw new Error(`${path}: the guard reads no source of this kind`);
  return kind;
}

/// The tokens that may hold `//` or `/*` that is no comment.
const TOKENS_WITH_TEXT = new Set<ts.SyntaxKind>([
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral,
  ts.SyntaxKind.TemplateHead,
  ts.SyntaxKind.TemplateMiddle,
  ts.SyntaxKind.TemplateTail,
  ts.SyntaxKind.RegularExpressionLiteral,
  ts.SyntaxKind.JsxText,
]);

// U+2028 and U+2029 are built, not written, so that no tool turns them into line breaks of this file.
const TERMINATOR = new RegExp(`[\\r\\n${String.fromCharCode(0x2028, 0x2029)}]`, 'g');

/// Where the line that holds `from` ends: at its terminator, or at the end of the text.
function lineEnd(text: string, from: number): number {
  TERMINATOR.lastIndex = from;
  const found = TERMINATOR.exec(text);
  return found === null ? text.length : found.index;
}

/// The first error of TypeScript's parser for a source, as a finding. TypeScript keeps them in the field `parseDiagnostics`
/// of the file, which its typings leave out; where a version of it does not have the field the guard stops, so that a
/// source never passes because the errors could not be read.
export function firstParseError(file: ts.SourceFile): Finding | undefined {
  const errors = (file as unknown as { parseDiagnostics?: unknown }).parseDiagnostics;
  if (!Array.isArray(errors)) {
    throw new Error('TypeScript does not list the parse errors of a source as `parseDiagnostics`: read them another way');
  }
  const first = errors[0] as ts.DiagnosticWithLocation | undefined;
  if (first === undefined) return undefined;
  return {
    line: file.getLineAndCharacterOfPosition(first.start).line + 1,
    pos: first.start,
    message: ts.flattenDiagnosticMessageText(first.messageText, '\n'),
  };
}

/// The expression with the parentheses round it taken off.
export function unparenthesized(node: ts.Expression): ts.Expression {
  let inner = node;
  while (ts.isParenthesizedExpression(inner)) inner = inner.expression;
  return inner;
}

/// Finds a member call. Parentheses end an optional chain, so a call outside them has the whole chain as its callee.
export function memberCallee(call: ts.CallExpression): ts.PropertyAccessExpression | ts.ElementAccessExpression | undefined {
  const callee = unparenthesized(call.expression);
  if (callee !== call.expression && ts.isOptionalChain(callee)) return undefined;
  if (ts.isPropertyAccessExpression(callee) || ts.isElementAccessExpression(callee)) return callee;
  return undefined;
}

export class Source {
  readonly path: string;
  readonly text: string;
  readonly file: ts.SourceFile;
  readonly unreadable: Finding | undefined;
  private found: Comment[] | undefined;

  constructor(path: string, text: string) {
    this.path = path;
    // Match TypeScript's file loader so a shebang after the UTF-8 BOM starts at offset zero.
    this.text = text.charCodeAt(0) === 0xfeff ? text.slice(1) : text;
    this.file = ts.createSourceFile(path, this.text, ts.ScriptTarget.Latest, true, scriptKindOf(path));
    this.unreadable = firstParseError(this.file);
  }

  /// The line, from one, that a position stands on.
  lineOf(pos: number): number {
    return this.file.getLineAndCharacterOfPosition(pos).line + 1;
  }

  /// Walks every node of the file once, each visitor looking at each node, and then finds the comments of the file.
  walk(visitors: readonly Visitor[]): void {
    // The tokens that comments are told from.
    const ranges: [number, number][] = [];
    const visit = (node: ts.Node): void => {
      if (TOKENS_WITH_TEXT.has(node.kind)) {
        // The text of a JSX element starts where the tag before it ends, and the tokens start after their own white space.
        ranges.push([node.kind === ts.SyntaxKind.JsxText ? node.pos : node.getStart(this.file), node.end]);
      }
      for (const visitor of visitors) visitor(node);
      ts.forEachChild(node, visit);
    };
    visit(this.file);
    ranges.sort((a, b) => a[0] - b[0]);
    this.found = this.findComments(ranges);
  }

  /// The comments of the file in the order they stand, after `walk`.
  comments(): readonly Comment[] {
    if (this.found === undefined) throw new Error(`${this.path}: the comments of a source are read after its walk`);
    return this.found;
  }

  private findComments(ranges: readonly [number, number][]): Comment[] {
    const text = this.text;
    const found: Comment[] = [];
    const add = (start: number, end: number, value: string): void => {
      found.push({ value, start, end, startLine: this.lineOf(start), endLine: this.lineOf(end) });
    };
    let at = text.startsWith('#!') ? lineEnd(text, 0) : 0;
    let range = 0;
    for (;;) {
      const slash = text.indexOf('/', at);
      if (slash < 0) break;
      while (range < ranges.length && ranges[range][1] <= slash) range += 1;
      if (range < ranges.length && ranges[range][0] <= slash) {
        at = ranges[range][1];
        continue;
      }
      const next = text.charCodeAt(slash + 1);
      if (next === 47) {
        const end = lineEnd(text, slash);
        add(slash, end, text.slice(slash + 2, end));
        at = end;
      } else if (next === 42) {
        const close = text.indexOf('*/', slash + 2);
        const end = close < 0 ? text.length : close + 2;
        add(slash, end, text.slice(slash + 2, close < 0 ? end : close));
        at = end;
      } else {
        at = slash + 1;
      }
    }
    return found;
  }

  /// Whether a comment is alone where it stands, or is the whole of a JSX container: nothing but `{` before it and `}`
  /// after it.
  alone(comment: Comment): boolean {
    const before = this.text.slice(this.file.getLineStarts()[comment.startLine - 1], comment.start).trim();
    const after = this.text.slice(comment.end, lineEnd(this.text, comment.end)).trim();
    return (before === '' || before === '{') && (after === '' || after === '}');
  }
}

/// Reads a source and runs the rules on it in one walk. A source TypeScript's parser finds an error in is given back as
/// `unreadable`, and no rule runs on it.
export function check(path: string, text: string, makers: readonly MakeRule[]): Checked {
  const source = new Source(path, text);
  if (source.unreadable !== undefined) return { unreadable: source.unreadable, findings: makers.map(() => []) };
  const rules = makers.map((make) => make(source));
  source.walk(rules.map((rule) => rule.visit));
  return {
    unreadable: undefined,
    findings: rules.map((rule) => rule.finish().sort((a, b) => a.pos - b.pos)),
  };
}
