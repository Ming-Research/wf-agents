// The values of a TOML text as they are written in it, as the engine shows a declaration's keys (`written_value` of
// `crates/web/src/settings.rs`): a value over several lines stays over them. The fixtures of the settings page take
// the declaration of this repository's project from `wf-agents.toml` by it, so that what they show is what the file
// holds.

export interface Written {
  /// The table the key is in: its header without the brackets, and nothing for the top level.
  table: string;
  key: string;
  /// The value as written: from its first character to its last, with a comment inside an array kept and one after it
  /// left out.
  value: string;
}

const HEADER = /^\s*\[\[?\s*([^\]]+?)\s*\]\]?\s*(#.*)?$/;
const ENTRY = /^\s*([A-Za-z0-9_-]+|"[^"]*")\s*=\s*/;

/// Every key of the text with its value as written, in the order of the file.
export function writtenValues(text: string): Written[] {
  const found: Written[] = [];
  let table = '';
  let at = 0;
  while (at < text.length) {
    const lineEnd = endOfLine(text, at);
    const line = text.slice(at, lineEnd);
    const header = HEADER.exec(line);
    const entry = ENTRY.exec(line);
    if (header) {
      table = header[1];
      at = lineEnd + 1;
    } else if (entry) {
      const start = at + entry[0].length;
      const end = endOfValue(text, start);
      found.push({ table, key: entry[1].replace(/^"|"$/g, ''), value: text.slice(start, end) });
      at = endOfLine(text, end) + 1;
    } else {
      at = lineEnd + 1;
    }
  }
  return found;
}

/// The value written for a key of a table, which must be there.
export function writtenValue(text: string, table: string, key: string): string {
  const found = writtenValues(text).find((w) => w.table === table && w.key === key);
  if (found === undefined) throw new Error(`the text has no key ${key} in [${table}]`);
  return found.value;
}

function endOfLine(text: string, from: number): number {
  const end = text.indexOf('\n', from);
  return end === -1 ? text.length : end;
}

/// Where the value that begins at `start` ends: after its last character that is not a space or a comment, where its
/// brackets are closed and its line ends.
function endOfValue(text: string, start: number): number {
  let depth = 0;
  let end = start;
  let i = start;
  while (i < text.length) {
    const c = text[i];
    if (c === '#') {
      i = endOfLine(text, i);
    } else if (c === '\n') {
      if (depth === 0) break;
      i += 1;
    } else if (text.startsWith('"""', i) || text.startsWith("'''", i)) {
      const close = text.indexOf(text.slice(i, i + 3), i + 3);
      i = close === -1 ? text.length : close + 3;
      end = i;
    } else if (c === '"' || c === "'") {
      i += 1;
      while (i < text.length && text[i] !== c && text[i] !== '\n') i += c === '"' && text[i] === '\\' ? 2 : 1;
      i += 1;
      end = i;
    } else {
      if (c === '[' || c === '{') depth += 1;
      if (c === ']' || c === '}') depth -= 1;
      i += 1;
      if (!/\s/.test(c)) end = i;
    }
  }
  return text.slice(start, end);
}
