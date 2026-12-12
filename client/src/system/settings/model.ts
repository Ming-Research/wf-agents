// The Settings view's model: the keys the page changes, what the owner typed and did not save (the draft), and the list of
// what is not saved that the bar at the foot of the page shows and Save sends. Every change is worked out from the
// draft against the file, so that a control that holds a value no section named still shows in the list and is saved.
// The functions here are the page's pure parts; the views that draw them are in this directory.

import type { Change as Shape, Fallback, SettingsPage, SettingsTable } from '../api';

/// A key the page changes: its tables and itself joined by dots, what it may be, and its value as the box shows it.
export interface Changeable {
  key: string;
  change: Shape;
  /// The value as written, or as the engine runs with it where the file leaves it out, or its default.
  value: string;
  /// The value the engine runs with, where it is not the one written.
  running: string | null;
  /// Whether the file leaves it out.
  leftOut: boolean;
  /// When a change of it takes effect, as the engine says: absent for a key the page opens beside one typed.
  takes?: 'atOnce' | 'atStart';
  /// Whether the page opened it beside a key typed, which is written with it: a price of a model a level is changed to
  /// that the file gives no price of ([`opened`]).
  opened?: boolean;
  /// The project whose table holds it, by the project's name; none for a key of the installation's own tables.
  project?: string;
  /// What the engine takes where the file leaves it out.
  default?: Fallback;
  /// The least a count may be, as the engine takes it.
  least?: number;
  /// The key whose value this key's may not pass.
  atMost?: string;
}

/// A value as TOML writes it, as the box shows it: a string without its quotes.
export function unquoted(text: string): string {
  if (text.startsWith('"')) {
    try {
      return JSON.parse(text) as string;
    } catch { // default: a TOML string JSON cannot read is shown with its quotes cut off
      return text.slice(1, -1);
    }
  }
  if (text.startsWith("'")) return text.slice(1, -1);
  return text;
}

const joined = (table: string, key: string) => (table === '' ? key : `${table}.${key}`);

/// The keys the page changes, in the order the file has them: the installation's own, then each project's, with the
/// project.
export function changeables(page: SettingsPage): Changeable[] {
  const of = (tables: SettingsTable[], project?: string): Changeable[] =>
    tables.flatMap((t) =>
      t.keys.flatMap((k) =>
        k.change === null
          ? []
          : [
              {
                key: joined(t.name, k.key),
                change: k.change,
                // default: a key the file leaves out has in its box what runs, else what the engine takes, or nothing;
                // `leftOut` and `running` go with it, so nothing is said as written that is not.
                value: unquoted(k.written ?? k.running ?? (k.default?.kind === 'value' ? k.default.value : '')),
                running: k.running,
                leftOut: k.written === null,
                ...(k.takes === undefined ? {} : { takes: k.takes }),
                ...(k.default === undefined ? {} : { default: k.default }),
                ...(k.least === undefined ? {} : { least: k.least }),
                ...(k.atMost === undefined ? {} : { atMost: k.atMost }),
                ...(project === undefined ? {} : { project }),
              },
            ],
      ),
    );
  return [...of(page.tables), ...page.projects.flatMap((p) => of(p.tables, p.name))];
}

/// A key as TOML writes it in a dotted key: bare where it may be, else quoted, as the engine writes it.
export function keyText(key: string): string {
  return /^[A-Za-z0-9_-]+$/.test(key) ? key : JSON.stringify(key);
}

/// The three prices of a model, as the file writes them under its program's table.
const PRICES = ['input', 'cached', 'output'] as const;

/// The keys the page opens as a level of a program that reports no cost of its rounds is given a model the file gives
/// no prices of: the model's three prices, each to be written with the model, right after its level's key; none for a
/// model whose prices the file gives, or that another level opened already.
export function opened(keys: Changeable[], valueOf: (c: Changeable) => string, priced: string[]): Changeable[] {
  const out: Changeable[] = [];
  for (const c of keys) {
    out.push(c);
    const level = /^agents\.programs\.([^.]+)\.models\.[^.]+$/.exec(c.key);
    const model = valueOf(c).trim();
    if (level === null || !priced.includes(level[1]) || model === '') continue;
    const table = `agents.programs.${level[1]}.prices.${keyText(model)}`;
    const named = (price: string) => [...keys, ...out].some((k) => k.key === `${table}.${price}`);
    if (PRICES.some(named)) continue;
    for (const price of PRICES) {
      out.push({
        key: `${table}.${price}`,
        change: { kind: 'price' },
        value: '',
        running: null,
        leftOut: true,
        opened: true,
      });
    }
  }
  return out;
}

/// What a key may be one of: the levels the file names.
export type Named = { levels: string[] };

/// The values a key that is one of what the file names may take, picked in a select; none for a key typed in a box.
export function choicesOf(c: Changeable, named: Named): string[] | null {
  switch (c.change.kind) {
    case 'level':
      return named.levels;
    default:
      return null;
  }
}

/// Why a value typed is not of the key's kind, as the route refuses it; none where it is. What the engine refuses of a
/// value of the right kind, such as no slots at all, its own reading of the file refuses as the change is saved; where
/// the engine's table gives a count its least, a smaller one is said here.
export function problem(c: Changeable, value: string, named: Named): string | null {
  switch (c.change.kind) {
    case 'name':
      return value.trim() !== '' && !/[\n\r]/.test(value) ? null : `${c.key} is a name on one line`;
    case 'count':
      if (!/^\d+$/.test(value)) return `${c.key} is a whole number`;
      return c.least !== undefined && Number(value) < c.least ? `${c.key} is a whole number, ${c.least} at least` : null;
    case 'level':
      return named.levels.includes(value) ? null : `${c.key} is one of the levels: ${named.levels.join(', ')}`;
    case 'price':
      return /^\d+(\.\d+)?$/.test(value.trim()) ? null : `${c.key} is a number of dollars a million tokens, none below nothing`;
    case 'dollars':
      return /^\d+(\.\d+)?$/.test(value.trim()) ? null : `${c.key} is a number of dollars, none below nothing`;
    case 'project':
      return value.trim() !== '' && !/[\n\r]/.test(value) ? null : `${c.key} is the name of one of the projects`;
    case 'names':
      return namesOf(value) === null ? `${c.key} is a list of names, each on one line` : null;
  }
}

/// The names a list key is typed as: written as the file writes a list, or separated by commas; none where it is no list of
/// names on one line each.
export function namesOf(text: string): string[] | null {
  const typed = text.trim();
  let names: unknown;
  if (typed.startsWith('[')) {
    try {
      names = JSON.parse(typed);
    } catch { // default: text that is not a list is no list of names
      return null;
    }
  } else {
    names = typed === '' ? [] : typed.split(',').map((name) => name.trim());
  }
  const ok = Array.isArray(names) && names.every((name) => typeof name === 'string' && name !== '' && !/[\n\r]/.test(name));
  return ok ? (names as string[]) : null;
}

/// A key's value as the route is sent it.
export function sent(c: Changeable, text: string): string | number | string[] {
  if (numeric(c)) return Number(text);
  // default: a text that is no list of names is a problem the page shows and the save refuses, so only a list reaches here.
  if (c.change.kind === 'names') return namesOf(text) ?? [];
  return text.trim();
}

/// Whether a key's value is sent as a number.
const numeric = (c: Changeable) => c.change.kind === 'count' || c.change.kind === 'price' || c.change.kind === 'dollars';

/// What the owner typed and did not save: each key the owner changed, with its value as typed.
export type Draft = Record<string, string>;

const DRAFT = 'settings-draft';

export function keptDraft(): Draft {
  try {
    const text = localStorage.getItem(DRAFT);
    if (text === null) return {};
    const draft: unknown = JSON.parse(text);
    const ok =
      typeof draft === 'object' &&
      draft !== null &&
      !Array.isArray(draft) &&
      Object.values(draft).every((v) => typeof v === 'string');
    return ok ? (draft as Draft) : {};
  } catch { // default: a draft this browser kept that cannot be read is no draft
    return {};
  }
}

export function keepDraft(draft: Draft) {
  try {
    if (Object.keys(draft).length === 0) localStorage.removeItem(DRAFT);
    else localStorage.setItem(DRAFT, JSON.stringify(draft));
  } catch { // default: a browser that refuses the draft keeps it for this page only
    // Kept for this page only.
  }
}

/// Of a draft, the keys still changed against the file as it is now: a key the file no longer has, or whose value the
/// file now has, is no longer a change.
export function stillChanged(draft: Draft, keys: Changeable[]): Draft {
  return Object.fromEntries(Object.entries(draft).filter(([key, v]) => keys.some((c) => c.key === key && c.value !== v)));
}

/// Whether the engine takes a key's saved value at once, as it says of the key; every other key waits for the engine to
/// start again.
export const atOnce = (c: Changeable) => c.takes === 'atOnce';

/// What a save says of when the engine takes what it saved, by the keys it set.
export function takes(keys: string[], all: Changeable[]): string {
  const now = keys.filter((key) => all.some((c) => c.key === key && atOnce(c)));
  if (now.length === 0) return 'The engine takes it as it starts again.';
  return now.length === keys.length
    ? 'The engine runs with it now.'
    : 'The engine runs with the slots now, and takes the rest as it starts again.';
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/// The sections of the page that hold keys, and the one each key is in: the Levels section the highest levels, the
/// levels and each program's command, models, contexts and prices; the Running section the slots of each project and
/// the two amounts of money; the Projects section the rest of what a project's tables hold; every other key is in Others.
export type SectionId = 'levels' | 'running' | 'projects' | 'others';

export function sectionOf(key: string): SectionId {
  if (/^projects\..+\.slots$/.test(key) || key === 'agents.work_budget_usd' || key === 'agents.let_on_allowance_usd') {
    return 'running';
  }
  if (key.startsWith('projects.')) return 'projects';
  if (
    key === 'agents.highest_level' ||
    key === 'items.highest_level' ||
    key.startsWith('agents.levels.') ||
    /^agents\.programs\.[^.]+\.(command|models\.|compact_at\.|prices\.)/.test(key)
  ) {
    return 'levels';
  }
  return 'others';
}

/// A key and the words the list of what is not saved names it by.
export interface Label {
  key: string;
  label: string;
}

/// A change not saved: what it is, what it was and is to be, and when it takes effect.
export interface Pending {
  /// The key, which names the change among the others.
  key: string;
  label: string;
  from: string;
  to: string;
  when: 'saved' | 'restart';
  /// What is still to be given before it may be saved, in words; none where nothing is.
  missing?: string;
}

/// A value as the list of what is not saved says it.
export const shown = (v: string) => (v === '' ? 'left out' : v);

/// Whether a key is a change: one the owner typed over the file's value, or one the page opened beside a choice, which is
/// written with it whatever it holds.
export const isChanged = (c: Changeable, valueOf: (c: Changeable) => string) => c.opened === true || valueOf(c) !== c.value;

/// What is still to be given before a key may be saved: a key the page opened beside a choice, which has no value yet.
export function missingOf(c: Changeable, value: string): string | undefined {
  return c.opened === true && value.trim() === '' ? 'still to be given' : undefined;
}

/// What is wrong with the values typed of the keys that are changes, one line for each; a key still to be given is said
/// where it is, and not here.
export function problemsOf(keys: Changeable[], valueOf: (c: Changeable) => string, named: Named): string[] {
  return keys
    .filter((c) => isChanged(c, valueOf) && missingOf(c, valueOf(c)) === undefined)
    .map((c) => problem(c, valueOf(c), named))
    .filter((p): p is string => p !== null);
}

/// The changes not saved, one for each key changed, in the order the sections give their labels, which is the page's;
/// a key no section labelled stands last, named by its key.
export function pendings(changed: Changeable[], valueOf: (c: Changeable) => string, ordered: Label[]): Pending[] {
  const byKey = new Map(changed.map((c) => [c.key, c]));
  const out: Pending[] = [];
  const seen = new Set<string>();
  const add = (c: Changeable, label: string) => {
    if (seen.has(c.key)) return;
    seen.add(c.key);
    const was = c.leftOut && c.default?.kind === 'value' && c.value !== '' ? `${c.value} (default)` : shown(c.value);
    const missing = missingOf(c, valueOf(c));
    out.push({
      key: c.key,
      label,
      from: was,
      to: shown(valueOf(c)),
      when: atOnce(c) ? 'saved' : 'restart',
      ...(missing === undefined ? {} : { missing }),
    });
  };
  for (const l of ordered) {
    const c = byKey.get(l.key);
    if (c !== undefined) add(c, l.label);
  }
  for (const c of changed) add(c, c.key);
  return out;
}

/// How far a count may go: the engine's own limits of it (its least, and the key it may not pass, as the engine's table of
/// the keys gives them) over the limits the page keeps beside them (`own`, the page's own choice of what is sensible),
/// each with where it comes from, said on pointing at the end it holds.
export interface Range {
  min: number;
  max: number;
  /// Where the least comes from, or none where it is the page's own.
  minFrom?: string;
  maxFrom?: string;
}

export function rangeOf(
  c: Changeable,
  keys: Changeable[],
  valueOf: (c: Changeable) => string,
  own: { min: number; max: number },
): Range {
  const range: Range = { ...own };
  if (c.least !== undefined && c.least > range.min) {
    range.min = c.least;
    range.minFrom = 'the engine takes no fewer';
  }
  const above = c.atMost === undefined ? undefined : keys.find((k) => k.key === c.atMost);
  const most = above === undefined ? NaN : Number(valueOf(above));
  if (Number.isFinite(most) && most < range.max) {
    range.max = most;
    range.maxFrom = `${c.atMost} is ${most}`;
  }
  for (const k of keys.filter((k) => k.atMost === c.key)) {
    const least = Number(valueOf(k));
    if (Number.isFinite(least) && least > range.min) {
      range.min = least;
      range.minFrom = `${k.key} is ${least}`;
    }
  }
  return range;
}

/// What the sections of the page that hold keys are given: the page as the engine read it, the keys shown with the value
/// each has now (what the owner typed, or the file's), and how a value is typed.
export interface SectionProps {
  page: SettingsPage;
  /// The keys the page changes that are shown now, in the order the file has them, with those the page opened.
  keys: Changeable[];
  valueOf: (c: Changeable) => string;
  set: (key: string, value: string) => void;
  named: Named;
}
