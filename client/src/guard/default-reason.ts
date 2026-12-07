// The rule of the page's guard of defaults (`default-reason.test.ts` runs it on every source of the page that is not a
// test): a value that is missing, or a failure that is dropped, may not be taken for another value without saying why
// beside the code (principle nothing-passes-for-normal). The Rust side of the guard is
// `crates/wf-agents/src/tests/silent.rs`, and the two read the reason alike: a comment that begins `default:` and goes
// on to say something, on the line of the code or in the comments that end on the line above it.
//
// What needs the reason: `??` and `??=`; `||` and `||=` whose right side is a literal, a signed number, a template
// without a substitution, an array, an object, a `new`, `void 0` or `undefined`, which is how a default is written
// with `||`; a `catch` whose body does not end in a `throw`; a `.catch` whose handler does not end in a `throw`, written `.catch` or
// `['catch']`; a `.then` given two handlers. `?.` gives no value of its own and needs nothing.
//
// The comment above the code stands alone on its lines, or is the only thing in a JSX container, `{/* default: .. */}`,
// which is how a comment is written among the children of an element.

import type { Rule } from 'eslint';

interface Position {
  line: number;
  column: number;
}

interface Location {
  start: Position;
  end: Position;
}

interface Comment {
  value: string;
  loc: Location;
}

interface Token {
  value: string;
  loc: Location;
}

interface Node {
  type: string;
  loc: Location;
  operator?: string;
  left?: Node;
  right?: Node;
  callee?: Node;
  property?: Node;
  computed?: boolean;
  arguments?: Node[];
  expressions?: Node[];
  argument?: Node;
  value?: unknown;
  name?: string;
  // The statements of a block, or the one body of a function or a catch clause.
  body?: Node | Node[];
}

interface Context {
  sourceCode: {
    lines: string[];
    getAllComments(): Comment[];
    getTokenAfter(node: Node, options: { filter: (token: Token) => boolean }): Token | null;
  };
  report(problem: { loc: Position; message: string }): void;
}

const MARKER = 'default:';

const reasonIn = (text: string): boolean => {
  const body = text.trim();
  return body.startsWith(MARKER) && body.slice(MARKER.length).trim() !== '';
};

// Whether a comment is alone where it stands, or is the whole of a JSX container: nothing but `{` before it and `}`
// after it.
const alone = (comment: Comment, lines: string[]): boolean => {
  const before = lines[comment.loc.start.line - 1].slice(0, comment.loc.start.column).trim();
  const after = lines[comment.loc.end.line - 1].slice(comment.loc.end.column).trim();
  return (before === '' || before === '{') && (after === '' || after === '}');
};

// Whether the code on a line (counted from one) has its reason beside it: in a comment that ends on that line, or in the
// run of comments, each alone on its lines, that ends on the line above.
const reasoned = (comments: Comment[], lines: string[], line: number): boolean => {
  if (comments.some((c) => c.loc.end.line === line && reasonIn(c.value))) return true;
  let above = line - 1;
  for (;;) {
    const found = comments.find((c) => c.loc.end.line === above && alone(c, lines));
    if (found === undefined) return false;
    if (reasonIn(found.value)) return true;
    above = found.loc.start.line - 1;
  }
};

const isFunction = (node: Node): boolean =>
  node.type === 'ArrowFunctionExpression' || node.type === 'FunctionExpression';

// Whether a block, or the body of a function or of a catch clause, ends in a `throw`: the failure is refused.
const endsInThrow = (node: Node | undefined): boolean => {
  if (node === undefined) return false;
  const body = isFunction(node) || node.type === 'CatchClause' ? node.body : node;
  if (body === undefined || Array.isArray(body) || body.type !== 'BlockStatement') return false;
  const statements = body.body;
  return Array.isArray(statements) && statements.at(-1)?.type === 'ThrowStatement';
};

// Whether the right side of an `||` is what a default is written as.
const literalDefault = (node: Node | undefined): boolean => {
  if (node === undefined) return false;
  if (node.type === 'Literal') return typeof node.value !== 'boolean';
  if (node.type === 'TemplateLiteral') return node.expressions?.length === 0;
  // A negative number is the operator `-` on a number.
  // `void 0` is how `undefined` is written without the name.
  if (node.type === 'UnaryExpression') {
    if (node.operator === 'void') return true;
    return (node.operator === '-' || node.operator === '+') && node.argument?.type === 'Literal';
  }
  return (
    node.type === 'ArrayExpression' ||
    node.type === 'ObjectExpression' ||
    node.type === 'NewExpression' ||
    (node.type === 'Identifier' && node.name === 'undefined')
  );
};

// The name a method is called by: `catch` in `p.catch` and in `p['catch']`.
const methodName = (callee: Node): string | undefined => {
  const property = callee.property;
  if (property === undefined) return undefined;
  if (callee.computed !== true) return property.name;
  return property.type === 'Literal' && typeof property.value === 'string' ? property.value : undefined;
};

export const defaultReason = {
  meta: { type: 'problem', schema: [] },
  create(context: Context) {
    const { sourceCode } = context;
    const comments = sourceCode.getAllComments();
    const check = (at: Position, what: string): void => {
      if (reasoned(comments, sourceCode.lines, at.line)) return;
      context.report({
        loc: at,
        message: `${what}: say why the value is right in a comment \`// default: ..\` on this line or directly above it, or refuse the case`,
      });
    };
    const operatorAt = (node: Node): Position => {
      const operator = node.operator;
      if (node.left === undefined) return node.loc.start;
      const token = sourceCode.getTokenAfter(node.left, { filter: (t) => t.value === operator });
      return token === null ? node.loc.start : token.loc.start;
    };
    const operation = (node: Node): void => {
      const operator = node.operator;
      if (operator === '??' || operator === '??=') {
        check(operatorAt(node), `\`${operator}\` takes a value for what is missing`);
      } else if ((operator === '||' || operator === '||=') && literalDefault(node.right)) {
        check(operatorAt(node), `\`${operator}\` with a literal takes a value for what is missing`);
      }
    };
    return {
      LogicalExpression: operation,
      AssignmentExpression: operation,
      CatchClause(node: Node) {
        if (!endsInThrow(node)) check(node.loc.start, 'a `catch` that does not end in a `throw` drops the failure');
      },
      CallExpression(node: Node) {
        const callee = node.callee;
        if (callee?.type !== 'MemberExpression' || callee.property === undefined) return;
        const method = methodName(callee);
        // default: the parser gives every call its list of arguments, so the empty list only stands for a field the type marks optional.
        const args = node.arguments ?? [];
        if (method === 'catch' && !endsInThrow(args[0])) {
          check(callee.property.loc.start, 'a `.catch` whose handler does not end in a `throw` drops the failure');
        } else if (method === 'then' && args.length >= 2) {
          check(callee.property.loc.start, 'a `.then` with a handler for the failure takes a value for it');
        }
      },
    };
  },
} as unknown as Rule.RuleModule;
