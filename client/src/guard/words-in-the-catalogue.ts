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
// that is no text (`className`, `key`, `role`, `type`, `name`, `id`, `kind`, `htmlFor`, `rel`, `target`, `d`, `data-*`),
// and a text that the browser reads and no one does: a list of fonts that ends in a generic family; a value made only of
// calls of the functions CSS defines (`calc(100% + var(--gap))`; a call of any other name is a word); a text made only of
// CSS rules (`.line { stroke: red; }`: selectors and blocks of declarations with nothing else round them, and a chain of bare
// names before a block is read as a sentence); and the argument of a call that reads CSS (`querySelector`,
// `querySelectorAll`, `closest`, `matches`, `matchMedia`).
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
  // Of a call: the function called, and its arguments.
  callee?: { type: string; property?: { type: string; name?: string } };
  arguments?: Node[];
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
const OTHER_ATTRIBUTES = new Set(['classname', 'key', 'role', 'type', 'name', 'id', 'kind', 'htmlfor', 'rel', 'target', 'd']);

/// The generic families a list of fonts ends in.
const GENERIC_FAMILIES = new Set([
  'serif',
  'sans-serif',
  'monospace',
  'cursive',
  'fantasy',
  'system-ui',
  'ui-serif',
  'ui-sans-serif',
  'ui-monospace',
  'ui-rounded',
]);

/// The functions CSS defines, by their names in lower case (CSS reads a name in any case): a text of calls of these and of no
/// other name is CSS, which the browser reads and no one does.
const CSS_FUNCTIONS = new Set([
  // Maths, and a value read from elsewhere.
  'calc', 'min', 'max', 'clamp', 'round', 'mod', 'rem', 'sin', 'cos', 'tan', 'asin', 'acos', 'atan', 'atan2', 'pow', 'sqrt',
  'hypot', 'log', 'exp', 'abs', 'sign', 'var', 'env', 'attr', 'url', 'src', 'image-set', 'counter', 'counters',
  // Colours and gradients.
  'rgb', 'rgba', 'hsl', 'hsla', 'hwb', 'lab', 'lch', 'oklab', 'oklch', 'color', 'color-mix', 'light-dark',
  'linear-gradient', 'radial-gradient', 'conic-gradient', 'repeating-linear-gradient', 'repeating-radial-gradient',
  'repeating-conic-gradient',
  // Transforms.
  'translate', 'translatex', 'translatey', 'translatez', 'translate3d', 'scale', 'scalex', 'scaley', 'scalez', 'scale3d',
  'rotate', 'rotatex', 'rotatey', 'rotatez', 'rotate3d', 'skew', 'skewx', 'skewy', 'matrix', 'matrix3d', 'perspective',
  // Filters and shapes.
  'blur', 'brightness', 'contrast', 'drop-shadow', 'grayscale', 'hue-rotate', 'invert', 'opacity', 'saturate', 'sepia',
  'circle', 'ellipse', 'inset', 'polygon', 'path', 'rect', 'xywh',
  // Timing and layout.
  'cubic-bezier', 'steps', 'linear', 'minmax', 'repeat', 'fit-content',
]);

/// The methods whose first argument is CSS: a selector, or a media query.
const CSS_CALLS = new Set(['querySelector', 'querySelectorAll', 'closest', 'matches', 'matchMedia']);

const COMPARISONS = new Set(['===', '!==', '==', '!=', 'in', 'instanceof']);

const hasLetter = (text: string): boolean => /\p{L}/u.test(text);

/// Whether a text says two or more words: separated by white space, each of two letters or more, so that the commands of an
/// SVG path (`M7 7 L17 17`) and a sum of one-letter names are none.
const saysWords = (text: string): boolean => text.split(/\s+/).filter((word) => /\p{L}{2}/u.test(word)).length >= 2;

/// Whether a text is a list of fonts, as `font-family` takes it: two or more items, the last a generic family.
const isFontList = (text: string): boolean => {
  const items = text.split(',');
  const last = items.at(-1);
  return items.length >= 2 && last !== undefined && GENERIC_FAMILIES.has(last.trim().toLowerCase());
};

/// Whether a text is made only of calls of CSS functions, as `calc(100% + var(--gap))` and `translate(1px, 2px) scale(2)`:
/// every name called in it, however deep, is one that CSS defines.
function isCssCalls(text: string): boolean {
  let rest = text.trim();
  if (rest === '') return false;
  while (rest !== '') {
    const call = /^[a-z][a-z0-9-]*\(/i.exec(rest);
    if (call === null) return false;
    let depth = 1;
    let end = call[0].length;
    for (; end < rest.length && depth > 0; end++) {
      if (rest[end] === '(') depth++;
      else if (rest[end] === ')') depth--;
    }
    if (depth !== 0) return false;
    rest = rest.slice(end).trim();
  }
  return [...text.matchAll(/([a-z][a-z0-9-]*)\(/gi)].every((call) => CSS_FUNCTIONS.has(call[1].toLowerCase()));
}

/// A compound selector with each part in brackets or parentheses shown as `_`: a name or `*`, then classes, ids, pseudo-classes
/// and `&`.
const COMPOUND_SELECTOR = /^(?:[a-z*][\w-]*)?(?:(?:[.#]|::?)[\w-]+|_|&)*$/i;

/// Whether a text is one selector and no sentence: compound selectors, with combinators between them or white space. A chain
/// of bare names (`Show the changes now`) is read as a sentence, as a selector has a class, a combinator or a pseudo-class
/// somewhere in it.
function isSelector(selector: string): boolean {
  const tokens = selector
    .replace(/\s*([>+~])\s*/g, ' $1 ')
    .split(/\s+/)
    .filter((token) => token !== '');
  if (tokens.length === 0) return false;
  if (!tokens.every((token) => /^[>+~]$/.test(token) || COMPOUND_SELECTOR.test(token))) return false;
  return tokens.length === 1 || !tokens.every((token) => /^[a-z][\w-]*$/i.test(token));
}

/// Whether the text before a block is what a CSS rule has there and no sentence: the name of an at-rule and what follows it
/// as written, or a list of selectors, each of which is judged alone.
function isRulePrelude(prelude: string): boolean {
  const text = prelude.trim();
  if (text === '') return false;
  if (text.startsWith('@')) return /^@[a-z][\w-]*(?:[\s(]|$)/i.test(text);
  return text
    .replace(/\[[^\]]*\]|\([^)]*\)/g, '_')
    .split(',')
    .every(isSelector);
}

/// Whether the inside of a block is rules (of a media rule), or declarations, the last of which needs no `;`.
function isRuleBlock(body: string): boolean {
  if (body.includes('{')) return isCssRules(body);
  const declarations = body
    .split(';')
    .map((declaration) => declaration.trim())
    .filter((declaration) => declaration !== '');
  return declarations.length > 0 && declarations.every((declaration) => /^-{0,2}[a-z][\w-]*\s*:/i.test(declaration));
}

/// Whether a text is made only of CSS rules, as `.line { stroke: red; }`: nothing stands before a rule's selector or after
/// its block that is not CSS.
function isCssRules(text: string): boolean {
  let rest = text.trim();
  if (rest === '') return false;
  while (rest !== '') {
    const open = rest.indexOf('{');
    if (open < 0 || !isRulePrelude(rest.slice(0, open))) return false;
    let depth = 1;
    let end = open + 1;
    for (; end < rest.length && depth > 0; end++) {
      if (rest[end] === '{') depth++;
      else if (rest[end] === '}') depth--;
    }
    if (depth !== 0 || !isRuleBlock(rest.slice(open + 1, end - 1))) return false;
    rest = rest.slice(end).trim();
  }
  return true;
}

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
    case 'CallExpression':
      return (
        parent.arguments?.[0] === node &&
        parent.callee?.type === 'MemberExpression' &&
        parent.callee.property?.name !== undefined &&
        CSS_CALLS.has(parent.callee.property.name)
      );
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
      } else if (saysWords(said) && !isFontList(said) && !isCssCalls(said) && !isCssRules(said)) {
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
