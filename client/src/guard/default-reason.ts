// The rule of the page's guard of defaults (`page-sources.test.ts` runs it on every source of the page that is not a
// test): a value that is missing, or a failure that is dropped, may not be taken for another value without saying why
// beside the code (principle nothing-passes-for-normal). The Rust side of the guard is
// `crates/repo_rules/src/silent.rs`, and the two read the reason alike: a comment that begins `default:` and goes
// on to say something, on the line of the code or in the comments that end on the line above it.
//
// What needs the reason: `??` and `??=`; `||` and `||=` whose right side is a literal, a signed number, a template
// without a substitution, an array, an object, a `new`, `void 0` or `undefined`, which is how a default is written
// with `||`; a `catch` whose body does not end in a `throw`; a `.catch` whose handler does not end in a `throw`, written `.catch` or
// `['catch']`; a `.then` given two handlers. `?.` gives no value of its own and needs nothing. Parentheses round an
// operand or a handler change nothing, and a private name `#catch` is no `catch`.
//
// The comment above the code stands alone on its lines, or is the only thing in a JSX container, `{/* default: .. */}`,
// which is how a comment is written among the children of an element.

import ts from 'typescript';

import { type Comment, type Finding, type MakeRule, memberCallee, unparenthesized } from './syntax-tree';

const MARKER = 'default:';

const reasonIn = (text: string): boolean => {
  const body = text.trim();
  return body.startsWith(MARKER) && body.slice(MARKER.length).trim() !== '';
};

/// What a literal of ECMAScript is: a number, a text, a regular expression, `null`, `true` and `false`.
const LITERALS = new Set<ts.SyntaxKind>([
  ts.SyntaxKind.NumericLiteral,
  ts.SyntaxKind.BigIntLiteral,
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.RegularExpressionLiteral,
  ts.SyntaxKind.NullKeyword,
  ts.SyntaxKind.TrueKeyword,
  ts.SyntaxKind.FalseKeyword,
]);

/// What stands on the right of an `||` that is written as a default: any literal but `true` and `false`, a template
/// without a substitution, an array, an object, a `new` and `void`.
const DEFAULTS = new Set<ts.SyntaxKind>([
  ts.SyntaxKind.NumericLiteral,
  ts.SyntaxKind.BigIntLiteral,
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.RegularExpressionLiteral,
  ts.SyntaxKind.NullKeyword,
  ts.SyntaxKind.NoSubstitutionTemplateLiteral,
  ts.SyntaxKind.ArrayLiteralExpression,
  ts.SyntaxKind.ObjectLiteralExpression,
  ts.SyntaxKind.NewExpression,
  // `void 0` is how `undefined` is written without the name.
  ts.SyntaxKind.VoidExpression,
]);

// Whether the right side of an `||` is what a default is written as.
const literalDefault = (expression: ts.Expression): boolean => {
  const node = unparenthesized(expression);
  if (DEFAULTS.has(node.kind)) return true;
  if (ts.isIdentifier(node)) return node.text === 'undefined';
  // A negative number is the operator `-` on a number.
  if (ts.isPrefixUnaryExpression(node)) {
    const signed = node.operator === ts.SyntaxKind.MinusToken || node.operator === ts.SyntaxKind.PlusToken;
    return signed && LITERALS.has(unparenthesized(node.operand).kind);
  }
  return false;
};

// Whether a block ends in a `throw`: the failure is refused.
const endsInThrow = (block: ts.Node | undefined): boolean =>
  block !== undefined && ts.isBlock(block) && block.statements.at(-1)?.kind === ts.SyntaxKind.ThrowStatement;

// Whether the handler of a failure is a function whose body ends in a `throw`.
const refuses = (handler: ts.Expression | undefined): boolean => {
  if (handler === undefined) return false;
  const fn = unparenthesized(handler);
  return (ts.isArrowFunction(fn) || ts.isFunctionExpression(fn)) && endsInThrow(fn.body);
};

export const defaultReason: MakeRule = (source) => {
  const places: { pos: number; what: string }[] = [];
  const place = (pos: number, what: string): void => {
    places.push({ pos, what });
  };
  return {
    visit(node) {
      if (ts.isBinaryExpression(node)) {
        const kind = node.operatorToken.kind;
        const at = node.operatorToken.getStart(source.file);
        const operator = source.text.slice(at, node.operatorToken.end);
        if (kind === ts.SyntaxKind.QuestionQuestionToken || kind === ts.SyntaxKind.QuestionQuestionEqualsToken) {
          place(at, `\`${operator}\` takes a value for what is missing`);
        } else if (
          (kind === ts.SyntaxKind.BarBarToken || kind === ts.SyntaxKind.BarBarEqualsToken) &&
          literalDefault(node.right)
        ) {
          place(at, `\`${operator}\` with a literal takes a value for what is missing`);
        }
      } else if (ts.isCatchClause(node)) {
        if (!endsInThrow(node.block)) {
          place(node.getStart(source.file), 'a `catch` that does not end in a `throw` drops the failure');
        }
      } else if (ts.isCallExpression(node)) {
        const callee = memberCallee(node);
        if (callee === undefined) return;
        let method: string | undefined;
        let at: number;
        if (ts.isPropertyAccessExpression(callee)) {
          method = ts.isIdentifier(callee.name) ? callee.name.text : undefined;
          at = callee.name.getStart(source.file);
        } else {
          const key = unparenthesized(callee.argumentExpression);
          method = ts.isStringLiteral(key) ? key.text : undefined;
          at = key.getStart(source.file);
        }
        if (method === 'catch' && !refuses(node.arguments.at(0))) {
          place(at, 'a `.catch` whose handler does not end in a `throw` drops the failure');
        } else if (method === 'then' && node.arguments.length >= 2) {
          place(at, 'a `.then` with a handler for the failure takes a value for it');
        }
      }
    },
    finish() {
      if (places.length === 0) return [];
      // The comments by the line they end on.
      const ending = new Map<number, Comment[]>();
      for (const comment of source.comments()) {
        const list = ending.get(comment.endLine);
        if (list === undefined) ending.set(comment.endLine, [comment]);
        else list.push(comment);
      }
      // Whether the code on a line has its reason beside it: in a comment that ends on that line, or in the run of
      // comments, each alone on its lines, that ends on the line above.
      const reasoned = (line: number): boolean => {
        if (ending.get(line)?.some((c) => reasonIn(c.value)) === true) return true;
        let above = line - 1;
        for (;;) {
          const found = ending.get(above)?.find((c) => source.alone(c));
          if (found === undefined) return false;
          if (reasonIn(found.value)) return true;
          above = found.startLine - 1;
        }
      };
      const findings: Finding[] = [];
      for (const { pos, what } of places) {
        const line = source.lineOf(pos);
        if (reasoned(line)) continue;
        findings.push({
          line,
          pos,
          message: `${what}: say why the value is right in a comment \`// default: ..\` on this line or directly above it, or refuse the case`,
        });
      }
      return findings;
    },
  };
};
