// The rule of the page's guard of text fields (`page-sources.test.ts` runs it on every source of `client/src` that is not
// a test): a native text input, a textarea or an editable element belongs to a draft control (principle
// typed-words-are-kept), so that what the owner types is kept. It finds an element that takes text where no draft control
// or kept Settings field stands. Properties spread into an element, in an object or a condition, are followed to the
// attribute they may set.

import ts from 'typescript';

import { decodeJsxText } from './jsx-entities';
import { type Finding, type MakeRule, unparenthesized } from './syntax-tree';

// These fields write through the Settings form or keep their own input before it joins that form.
const settings: Record<string, Record<string, string>> = {
  'AccountsSection.tsx': {
    Accounts: 'onChange={(e) => typeName(e.target.value)}',
    CeilingRow: 'onChange={(e) => typeCeiling(e.target.value)}',
  },
  'KeyTable.tsx': {
    SessionLimit: 'onChange={(e) => onChange(e.target.value)}',
    ValueBox: 'onChange={(e) => onChange(e.target.value)}',
  },
  'LevelsTable.tsx': { LevelsTable: 'onChange={(e) => set(description.key, e.target.value)}' },
  'ProgramLevels.tsx': {
    ModelPick: 'onChange={(e) => onChange(e.target.value)}',
    PriceBox: 'onChange={(e) => onChange(e.target.value)}',
  },
  'ProjectsSection.tsx': { AddedRow: 'onChange={(e) => setAdded(a.id, field, e.target.value)}' },
  'controls.tsx': { TextBox: 'onChange={(e) => onChange(e.target.value)}', NameTags: 'onChange={(e) => type(e.target.value)}' },
};

const nonText = new Set(['button', 'checkbox', 'color', 'file', 'hidden', 'image', 'radio', 'range', 'reset', 'submit']);
const settingsPath = /(?:^|\/)client\/src\/system\/settings\/([^/]+)$/;
const message = 'Use a draft field for text that the owner can edit';

type Member = ts.JsxAttributeLike | ts.ObjectLiteralElementLike;

const unknown = Symbol('property of an opaque spread');
type Property = Member | typeof unknown | undefined;

/// What ECMAScript calls a literal: a text, a number, a regular expression, `null`, `true` and `false`; a template is none.
const LITERALS = new Set<ts.SyntaxKind>([
  ts.SyntaxKind.StringLiteral,
  ts.SyntaxKind.NumericLiteral,
  ts.SyntaxKind.BigIntLiteral,
  ts.SyntaxKind.RegularExpressionLiteral,
  ts.SyntaxKind.NullKeyword,
  ts.SyntaxKind.TrueKeyword,
  ts.SyntaxKind.FalseKeyword,
]);

function spreadProperty(expression: ts.Expression | undefined, name: string, opaque: boolean): Property[] {
  const node = expression === undefined ? undefined : unparenthesized(expression);
  if (node !== undefined) {
    if (ts.isAsExpression(node) || ts.isSatisfiesExpression(node) || ts.isNonNullExpression(node)) {
      return spreadProperty(node.expression, name, opaque);
    }
    if (ts.isObjectLiteralExpression(node)) return properties(node.properties, name, opaque);
    if (ts.isConditionalExpression(node)) {
      return [...spreadProperty(node.whenTrue, name, opaque), ...spreadProperty(node.whenFalse, name, opaque)];
    }
    if (ts.isBinaryExpression(node)) {
      const operator = node.operatorToken.kind;
      if (operator === ts.SyntaxKind.AmpersandAmpersandToken) return [undefined, ...spreadProperty(node.right, name, opaque)];
      if (operator === ts.SyntaxKind.BarBarToken || operator === ts.SyntaxKind.QuestionQuestionToken) {
        return [...spreadProperty(node.left, name, opaque), ...spreadProperty(node.right, name, opaque)];
      }
    }
  }
  // A literal spread cannot supply a named attribute. Other expressions may hide an override.
  return [opaque && !(node !== undefined && LITERALS.has(node.kind)) ? unknown : undefined];
}

// Resolve properties in override order. Earlier values still apply in branches where a later spread omits the
// property. For contentEditable, look for explicit settings without treating every forwarded prop as editable.
function properties(props: readonly Member[], name: string, opaque: boolean): Property[] {
  const found: Property[] = [];
  for (let i = props.length - 1; i >= 0; i -= 1) {
    const prop = props[i];
    if (ts.isJsxSpreadAttribute(prop) || ts.isSpreadAssignment(prop)) {
      const alternatives = spreadProperty(prop.expression, name, opaque);
      for (const candidate of alternatives) {
        if (candidate !== undefined) found.push(candidate);
      }
      if (!alternatives.includes(undefined)) return found;
    } else if (ts.isJsxAttribute(prop)) {
      if (ts.isIdentifier(prop.name) && prop.name.text === name) return [...found, prop];
    } else {
      const key = prop.name;
      if (ts.isIdentifier(key) || ts.isStringLiteral(key)) {
        if (key.text === name) return [...found, prop];
      } else if (ts.isComputedPropertyName(key)) {
        const expression = unparenthesized(key.expression);
        if (ts.isStringLiteral(expression)) {
          if (expression.text === name) return [...found, prop];
        } else if (opaque && !LITERALS.has(expression.kind)) {
          return [...found, unknown];
        }
      }
    }
  }
  return [...found, undefined];
}

/// The value a literal stands for: a text, `true`, `false` or `null`; any other expression has none.
function valueOf(expression: ts.Expression): unknown {
  const node = unparenthesized(expression);
  if (ts.isStringLiteral(node)) return node.text;
  if (node.kind === ts.SyntaxKind.TrueKeyword) return true;
  if (node.kind === ts.SyntaxKind.FalseKeyword) return false;
  if (node.kind === ts.SyntaxKind.NullKeyword) return null;
  return undefined;
}

function literal(node: Property): unknown {
  if (node === unknown) return unknown;
  if (node === undefined) return undefined;
  if (ts.isJsxAttribute(node)) {
    const value = node.initializer;
    if (value === undefined) return null;
    // The string of an attribute is read with its entities decoded, as JSX reads it.
    if (ts.isStringLiteral(value)) return decodeJsxText(value.text);
    return ts.isJsxExpression(value) && value.expression !== undefined ? valueOf(value.expression) : undefined;
  }
  return ts.isPropertyAssignment(node) ? valueOf(node.initializer) : undefined;
}

export const keptTextFields: MakeRule = (source) => {
  const findings: Finding[] = [];
  const used = new Set<string>();
  return {
    visit(node) {
      if (!ts.isJsxOpeningElement(node) && !ts.isJsxSelfClosingElement(node)) return;
      const attributes = node.attributes.properties;
      const report = (): void => {
        const pos = node.getStart(source.file);
        findings.push({ line: source.lineOf(pos), pos, message });
      };
      const editable = properties(attributes, 'contentEditable', false).some((setting) => {
        const value = literal(setting);
        return setting !== undefined && value !== false && value !== 'false';
      });
      if (editable) {
        report();
        return;
      }

      const name = ts.isIdentifier(node.tagName) ? node.tagName.text : undefined;
      if (name !== 'input' && name !== 'textarea') return;
      if (name === 'input' && properties(attributes, 'type', true).every((setting) => {
        const type = literal(setting);
        return typeof type === 'string' && (type === 'password' || nonText.has(type));
      })) return;

      let above = node.parent as ts.Node | undefined;
      while (above !== undefined && !ts.isFunctionDeclaration(above)) above = above.parent;
      const owner = above?.name?.text;
      const changes = properties(attributes, 'onChange', true);
      const change = changes.length === 1 ? changes[0] : undefined;
      const settingsFile = settingsPath.exec(source.path)?.[1];
      const handler = change === undefined || change === unknown ? undefined : change.getText(source.file);
      if (source.path.endsWith('/client/src/console/draft-fields.tsx') || source.path === 'client/src/console/draft-fields.tsx') {
        if (owner === (name === 'input' ? 'DraftInput' : 'DraftTextarea') && handler === 'onChange={(e) => draft.type(e.target.value)}' && !used.has(owner)) {
          used.add(owner);
          return;
        }
      }
      if (name === 'input' && settingsFile !== undefined && typeof owner === 'string' && !used.has(owner) &&
          handler !== undefined && settings[settingsFile]?.[owner] === handler) {
        used.add(owner);
        return;
      }
      report();
    },
    finish: () => findings,
  };
};
