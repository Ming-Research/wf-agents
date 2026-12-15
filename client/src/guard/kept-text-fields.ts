import type { Rule, SourceCode } from 'eslint';

type ParsedNode = Parameters<SourceCode['getAncestors']>[0];

interface Node {
  type: string;
  name?: string | Node;
  id?: Node;
  attributes?: Node[];
  properties?: Node[];
  argument?: Node;
  key?: Node;
  computed?: boolean;
  value?: Node | string | boolean | null;
  expression?: Node;
  consequent?: Node;
  alternate?: Node;
  operator?: string;
  left?: Node;
  right?: Node;
  loc: { start: { line: number; column: number }; end: { line: number; column: number } };
}

// These fields write through the Settings form or keep their own input before it joins that form.
const settings: Record<string, Record<string, string>> = {
  'AccountsSection.tsx': { Accounts: 'onChange={(e) => typeName(e.target.value)}' },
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

const unknown = Symbol('property of an opaque spread');
type Property = Node | typeof unknown | undefined;

function spreadProperty(node: Node | undefined, name: string, opaque: boolean): Property[] {
  if (node?.type === 'TSAsExpression' || node?.type === 'TSSatisfiesExpression' || node?.type === 'TSNonNullExpression') {
    return spreadProperty(node.expression, name, opaque);
  }
  if (node?.type === 'ObjectExpression' && node.properties !== undefined) return properties(node.properties, name, opaque);
  if (node?.type === 'ConditionalExpression') {
    return [...spreadProperty(node.consequent, name, opaque), ...spreadProperty(node.alternate, name, opaque)];
  }
  if (node?.type === 'LogicalExpression') {
    if (node.operator === '&&') return [undefined, ...spreadProperty(node.right, name, opaque)];
    if (node.operator === '||' || node.operator === '??') {
      return [...spreadProperty(node.left, name, opaque), ...spreadProperty(node.right, name, opaque)];
    }
  }
  // A literal spread cannot supply a named attribute. Other expressions may hide an override.
  return [opaque && node?.type !== 'Literal' ? unknown : undefined];
}

// Resolve properties in override order. Earlier values still apply in branches where a later spread omits the
// property. For contentEditable, look for explicit settings without treating every forwarded prop as editable.
function properties(props: Node[], name: string, opaque: boolean): Property[] {
  const found: Property[] = [];
  for (let i = props.length - 1; i >= 0; i -= 1) {
    const prop = props[i];
    if (prop.type === 'JSXSpreadAttribute' || prop.type === 'SpreadElement') {
      const alternatives = spreadProperty(prop.argument, name, opaque);
      for (const candidate of alternatives) {
        if (candidate !== undefined) found.push(candidate);
      }
      if (!alternatives.includes(undefined)) return found;
    } else if (prop.type === 'JSXAttribute') {
      if (typeof prop.name === 'object' && prop.name.name === name) return [...found, prop];
    } else if (prop.type === 'Property') {
      const key = prop.key;
      if (key?.type === 'Literal' ? key.value === name : !prop.computed && key?.name === name) return [...found, prop];
      if (opaque && prop.computed && key?.type !== 'Literal') return [...found, unknown];
    }
  }
  return [...found, undefined];
}

function literal(node: Property): unknown {
  if (node === unknown) return unknown;
  const value = node?.value;
  if (typeof value !== 'object' || value === null) return value;
  return value.type === 'JSXExpressionContainer' ? value.expression?.value : value.value;
}

export const keptTextFields: Rule.RuleModule = {
  create(context) {
    const filename = context.filename;
    const used = new Set<string>();
    return {
      JSXOpeningElement(raw: ParsedNode) {
        const node = raw as unknown as Node;
        if (node.attributes === undefined) return;
        const editable = properties(node.attributes, 'contentEditable', false).some((setting) => {
          const value = literal(setting);
          return setting !== undefined && value !== false && value !== 'false';
        });
        if (editable) {
          context.report({ loc: node.loc, message });
          return;
        }

        const name = typeof node.name === 'object' ? node.name.name : undefined;
        if (name !== 'input' && name !== 'textarea') return;
        if (name === 'input' && properties(node.attributes, 'type', true).every((setting) => {
          const type = literal(setting);
          return typeof type === 'string' && (type === 'password' || nonText.has(type));
        })) return;

        const owner = (context.sourceCode.getAncestors(raw) as unknown as Node[])
          .findLast((ancestor) => ancestor.type === 'FunctionDeclaration')?.id?.name;
        const changes = properties(node.attributes, 'onChange', true);
        const change = changes.length === 1 ? changes[0] : undefined;
        const settingsFile = settingsPath.exec(filename)?.[1];
        const handler = change === undefined || change === unknown ? undefined : context.sourceCode.getText(change as unknown as ParsedNode);
        if (filename.endsWith('/client/src/console/draft-fields.tsx') || filename === 'client/src/console/draft-fields.tsx') {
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
        context.report({ loc: node.loc, message });
      },
    };
  },
};
