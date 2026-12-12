// The rule of the page's guard of words (`page-sources.test.ts` runs it on every source of the page that is not a test,
// not under `guard/` and not a catalogue file): the page's own words are in one catalogue, `words.ts` and
// `works/words.ts`, and no source says one where it draws (principle one-catalogue-of-words). A sentence written where it
// is used ends up in another language or names one thing two ways; the catalogue is where the owner's page learns each
// name once.
//
// What it finds: the text of a JSX element, and any text in a `title`, `aria-label`, `placeholder` or `alt`, however
// short, as long as it has a letter; and a string or a template of any other place that says two or more words (a word has
// two letters or more), in the
// words of the page whether it is shown at once or passed on. What it leaves be: the source of an import or an export, a
// property's name, the operand of a comparison, a `case`, a directive, a type's literal, and the value of an attribute
// that is no text (`className`, `key`, `role`, `type`, `name`, `id`, `kind`, `htmlFor`, `rel`, `target`, `data-*`).
//
// What it cannot find: a single word that is passed on through a variable, an array or an object and shown elsewhere.
// Such a word is moved by hand to the catalogue where it is read.

import type { Rule } from 'eslint';

interface Position {
  line: number;
  column: number;
}

interface Node {
  type: string;
  loc: { start: Position; end: Position };
  value?: unknown;
  operator?: string;
  computed?: boolean;
  key?: Node;
  source?: Node;
  test?: Node;
  directive?: string;
  quasis?: { value: { cooked?: string | null; raw: string } }[];
  // The name of a JSX attribute: an identifier, or a namespace and a name.
  name?: { type: string; name?: string | { name: string }; namespace?: { name: string } };
}

interface Context {
  sourceCode: { getAncestors(node: Node): Node[] };
  report(problem: { loc: Position; message: string }): void;
}

/// The attributes whose text is read by the owner, of any length.
const TEXT_ATTRIBUTES = new Set(['title', 'aria-label', 'placeholder', 'alt']);

/// The attributes whose text is no words of the page: names and lists of tokens the browser or the code reads.
const OTHER_ATTRIBUTES = new Set(['classname', 'key', 'role', 'type', 'name', 'id', 'kind', 'htmlfor', 'rel', 'target']);

const COMPARISONS = new Set(['===', '!==', '==', '!=', 'in', 'instanceof']);

const hasLetter = (text: string): boolean => /\p{L}/u.test(text);

/// Whether a text says two or more words: separated by white space, each of two letters or more, so that the commands of an
/// SVG path (`M7 7 L17 17`) and a sum of one-letter names are none.
const saysWords = (text: string): boolean => text.split(/\s+/).filter((word) => /\p{L}{2}/u.test(word)).length >= 2;

/// The name of a JSX attribute as written, with a namespace before it.
function attributeName(attribute: Node): string {
  const name = attribute.name;
  if (name === undefined) return '';
  if (name.type === 'JSXNamespacedName') {
    const inner = name.name;
    // default: a namespace or a name the parser does not give is no text, which no attribute list names.
    return `${name.namespace?.name ?? ''}:${typeof inner === 'object' ? inner.name : (inner ?? '')}`;
  }
  return typeof name.name === 'string' ? name.name : '';
}

/// Whether the place of a text, by its nearest ancestors, is one that holds no word of the page.
function nowhereToRead(node: Node, parent: Node | undefined): boolean {
  if (parent === undefined) return false;
  switch (parent.type) {
    case 'ImportDeclaration':
    case 'ExportAllDeclaration':
    case 'ExportNamedDeclaration':
    case 'ImportAttribute':
    case 'TSLiteralType':
    case 'TSEnumMember':
    case 'TSExternalModuleReference':
    case 'TSImportType':
    case 'TSModuleDeclaration':
      return true;
    case 'SwitchCase':
      return parent.test === node;
    case 'BinaryExpression':
      return parent.operator !== undefined && COMPARISONS.has(parent.operator);
    case 'ExpressionStatement':
      return parent.directive !== undefined;
    case 'Property':
    case 'PropertyDefinition':
    case 'MethodDefinition':
    case 'TSPropertySignature':
    case 'TSMethodSignature':
      return parent.key === node && parent.computed !== true;
    default:
      return false;
  }
}

export const wordsInTheCatalogue = {
  meta: { type: 'problem', schema: [] },
  create(context: Context) {
    const { sourceCode } = context;
    const say = (node: Node): void =>
      context.report({
        loc: node.loc.start,
        message: 'the page says its own words from the catalogue (`works/words.ts`, `words.ts`): move this text there and use it here',
      });
    /// A text of a string or a template: what the nearest attribute that holds it asks, else whether it says words.
    const text = (node: Node, said: string): void => {
      const above = sourceCode.getAncestors(node);
      if (nowhereToRead(node, above.at(-1))) return;
      const attribute = [...above].reverse().find((a) => a.type === 'JSXAttribute');
      const name = attribute === undefined ? '' : attributeName(attribute).toLowerCase();
      if (TEXT_ATTRIBUTES.has(name)) {
        if (hasLetter(said)) say(node);
      } else if (OTHER_ATTRIBUTES.has(name) || name.startsWith('data-')) {
        // An attribute that is no text of the page.
      } else if (saysWords(said)) {
        say(node);
      }
    };
    return {
      JSXText(node: Node) {
        if (typeof node.value === 'string' && hasLetter(node.value)) say(node);
      },
      Literal(node: Node) {
        if (typeof node.value === 'string') text(node, node.value);
      },
      TemplateLiteral(node: Node) {
        // default: the parser gives a template its parts, so the empty list only stands for a field the type marks optional;
        // a part with no cooked text, which an invalid escape leaves, is read as written.
        text(node, (node.quasis ?? []).map((q) => q.value.cooked ?? q.value.raw).join(''));
      },
    };
  },
} as unknown as Rule.RuleModule;
