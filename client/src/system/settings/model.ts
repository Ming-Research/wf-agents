// The Settings view's model: the keys the page changes, what the owner typed and did not save (the draft), and the list of
// what is not saved that the bar at the foot of the page shows and Save sends. Every change is worked out from the
// draft against the file, so that a control that holds a value no section named still shows in the list and is saved.
// The functions here are the page's pure parts; the views that draw them are in this directory.

import {
  SETTINGS_ACCOUNT_WORDS,
  SETTINGS_EFFORT_WORDS,
  SETTINGS_KEY_WORDS as keyWords,
  SETTINGS_LEVEL_WORDS,
  SETTINGS_PROGRAM_WORDS,
  SETTINGS_PROJECT_WORDS,
} from '../../works/words';
import type { AccountsPage, Change as Shape, Fallback, SettingsPage, SettingsTable } from '../api';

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
  /// Of the effort of a flow's cell, the effort the cell's own file sets, in force where the file of the settings leaves it out.
  flowsOwn?: string;
}

/// The key of the effort of a flow's cell at a level.
export const effortKey = (flow: string, cell: string, level: string) =>
  `agents.efforts.${keyText(flow)}.${keyText(cell)}.${keyText(level)}`;

/// Whether the file may leave a key out by an empty box: what stands in force then is a state of its own.
const emptied = (c: { change: Shape; default?: Fallback }) =>
  (c.change.kind === 'count' || c.change.kind === 'effort') && c.default?.kind === 'unset';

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

export const joined = (table: string, key: string) => (table === '' ? key : `${table}.${key}`);

/// The keys the page changes, in the order the file has them: the installation's own, then each project's, with the
/// project.
export function changeables(page: SettingsPage): Changeable[] {
  const efforts = new Map(
    page.flows.flatMap((f) => f.cells.flatMap((c) => page.levels.map((l) => [effortKey(f.name, c.id, l), c.effort] as const))),
  );
  const of = (tables: SettingsTable[], project?: string): Changeable[] =>
    tables.flatMap((t) =>
      t.keys.flatMap((k) => {
        if (k.change === null) return [];
        const key = joined(t.name, k.key);
        const own = efforts.get(key);
        return [
          {
            key,
            change: k.change,
            // A cleared optional count or effort must stay empty while the old value is still running.
            value: k.written === null && emptied({ change: k.change, default: k.default })
              ? ''
              // default: other absent keys show the running value, then the declared default, else an empty box.
              : unquoted(k.written ?? k.running ?? (k.default?.kind === 'value' ? k.default.value : '')),
            running: k.running,
            leftOut: k.written === null,
            ...(k.default === undefined ? {} : { default: k.default }),
            ...(k.least === undefined ? {} : { least: k.least }),
            ...(k.atMost === undefined ? {} : { atMost: k.atMost }),
            ...(project === undefined ? {} : { project }),
            ...(own == null ? {} : { flowsOwn: own }),
          },
        ];
      }),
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

/// What a key may be one of: the levels the file names, and the efforts a round may run at.
export type Named = { levels: string[]; efforts?: string[]; programs?: SettingsPage['programs']; configured?: Set<string> };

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
/// value of the right kind its own reading of the file refuses as the change is saved; where the engine's table gives a
/// count its least, a smaller one is said here.
export function problem(c: Changeable, value: string, named: Named): string | null {
  switch (c.change.kind) {
    case 'name':
      return value.trim() !== '' && !/[\n\r]/.test(value) ? null : keyWords.isName(c.key);
    case 'count': {
      if (value === '' && c.default?.kind === 'unset') return null;
      if (!/^\d+$/.test(value)) return keyWords.isCount(c.key);
      const compact = /^agents\.programs\.([^.]+)\.compact_at\.[^.]+$/.exec(c.key);
      const shared = c.key.endsWith('.new_session_at');
      const outside = named.programs?.find((p) => {
        const applies = shared ? named.configured?.has(p.name) : compact?.[1] === p.name;
        return applies && (Number(value) < p.compactRange[0] || Number(value) > p.compactRange[1]);
      });
      if (outside) return `${c.key} — ${SETTINGS_PROGRAM_WORDS.contextRange(outside.name, ...outside.compactRange)}`;
      return c.least !== undefined && Number(value) < c.least ? keyWords.isCountLeast(c.key, c.least) : null;
    }
    case 'level':
      return named.levels.includes(value) ? null : keyWords.isLevel(c.key, named.levels);
    case 'price':
      return /^\d+(\.\d+)?$/.test(value.trim()) ? null : keyWords.isPrice(c.key);
    case 'dollars':
      return /^\d+(\.\d+)?$/.test(value.trim()) ? null : keyWords.isDollars(c.key);
    case 'project':
      return value.trim() !== '' && !/[\n\r]/.test(value) ? null : keyWords.isProject(c.key);
    case 'names':
      return namesOf(value) === null ? keyWords.isNames(c.key) : null;
    case 'effort': {
      // default: with no efforts given, none is one of them, and the value is refused.
      const efforts = named.efforts ?? [];
      return (value === '' && emptied(c)) || efforts.includes(value) ? null : keyWords.isEffort(c.key, efforts);
    }
  }
}

/// The names a list key is typed as: written as the file writes a list, or separated by commas; none where it is no list of
/// names on one line each.
export function namesOf(text: string): string[] | null {
  const typed = text.trim();
  let names: unknown;
  if (typed.startsWith('[')) {
    try {
      // A list the file writes over lines may end with a comma, which TOML allows and JSON does not.
      names = JSON.parse(typed.replace(/,(\s*)\]$/, '$1]'));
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
export function sent(c: Changeable, text: string): string | number | string[] | null {
  if (text === '' && emptied(c)) return null;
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
/// file now has, is no longer a change. A project added and an account's usage ceiling are no keys of the file, and are
/// left as they are.
export function stillChanged(draft: Draft, keys: Changeable[]): Draft {
  return Object.fromEntries(
    Object.entries(draft).filter(
      ([key, v]) => isAddedKey(key) || isCeilingKey(key) || keys.some((c) => c.key === key && c.value !== v),
    ),
  );
}

export const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

/// The sections of the page that hold keys, and the one each key is in: the Levels section the highest levels, the
/// levels and each program's models, contexts and prices; the Reasoning effort section the efforts; the Running section the slots of each project and
/// the two amounts of money; the Projects section the rest of what a project's tables hold; every other key is in Others.
export type SectionId = 'levels' | 'efforts' | 'running' | 'projects' | 'others';

export function sectionOf(key: string): SectionId {
  if (/^projects\..+\.slots$/.test(key) || key === 'agents.work_budget_usd' || key === 'agents.let_on_allowance_usd') {
    return 'running';
  }
  if (key.startsWith('projects.')) return 'projects';
  if (key.startsWith('agents.efforts.')) return 'efforts';
  if (
    key === 'agents.highest_level' ||
    key === 'items.highest_level' ||
    key.startsWith('agents.levels.') ||
    /^agents\.programs\.[^.]+\.(models\.|compact_at\.|prices\.)/.test(key)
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

/// A change not saved: what it is, and what it was and is to be.
export interface Pending {
  /// The key, which names the change among the others.
  key: string;
  label: string;
  /// What it was; none for a project added, which was none.
  from: string | null;
  to: string;
  /// What is still to be given before it may be saved, said whole as the bar says it in red; none where nothing is.
  missing?: string;
}

/// A value as the list of what is not saved says it.
export const shown = (v: string) => (v === '' ? keyWords.leftOut : v);

/// Whether a key is a change: one the owner typed over the file's value, or one the page opened beside a choice, which is
/// written with it whatever it holds.
export const isChanged = (c: Changeable, valueOf: (c: Changeable) => string) => c.opened === true || valueOf(c) !== c.value;

/// What is still to be given before a key may be saved: a key the page opened beside a choice, which has no value yet.
export function missingOf(c: Changeable, value: string): string | undefined {
  return c.opened === true && value.trim() === '' ? keyWords.stillToGive : undefined;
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
    const display = (text: string) => {
      if (text === '' && c.key.includes('.compact_at.')) return SETTINGS_LEVEL_WORDS.modelDefault;
      if (text === '' && c.key.endsWith('.new_session_at')) return SETTINGS_LEVEL_WORDS.keepSession;
      if (text === '' && c.change.kind === 'effort') return SETTINGS_EFFORT_WORDS.flowsOwn(c.flowsOwn);
      return shown(text);
    };
    const was = c.leftOut && c.default?.kind === 'value' && c.value !== '' ? `${c.value} (default)` : display(c.value);
    const missing = missingOf(c, valueOf(c));
    out.push({
      key: c.key,
      label,
      from: was,
      to: display(valueOf(c)),
      ...(missing === undefined ? {} : { missing: `${label}: ${missing}` }),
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
    range.minFrom = keyWords.noFewer;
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
  /// The projects added on the page and not saved, and how a section adds one (with the machines ticked at first) and takes
  /// one out; what is wrong with what was typed of them.
  added: Added[];
  addedProblems: string[];
  addProject: (machines: string[]) => void;
  dropProject: (id: number) => void;
  /// Sets one field of a project added on the page.
  setAdded: (id: number, field: AddedField, value: string) => void;
  page: SettingsPage;
  /// The keys the page changes that are shown now, in the order the file has them, with those the page opened.
  keys: Changeable[];
  valueOf: (c: Changeable) => string;
  set: (key: string, value: string) => void;
  named: Named;
}

/// Whether the file has no table of the project: its slots are the engine's as it started, which no change of one key
/// writes into the file, since a project's table needs its checkout and its main branch to read.
export function lacksTable(page: SettingsPage, project: string): boolean {
  const own = page.projects.find((p) => p.name === project)?.tables.find((t) => t.name === `projects.${project}`);
  return own?.leftOut === true;
}

/// The prefix of the draft's keys of a project added on the page: they stand in the draft and in no file, until the save
/// writes them.
const ADDED = 'new.';

/// What is typed of a project added on the page.
export type AddedField = 'name' | 'repo' | 'main' | 'repository' | 'slots' | 'runners';

export const addedKey = (id: number, field: AddedField) => `${ADDED}${id}.${field}`;

/// Whether a key of the draft is of a project added on the page.
export const isAddedKey = (key: string) => key.startsWith(ADDED);

/// A project added on the page and not saved, as it stands in the draft.
export interface Added {
  id: number;
  name: string;
  repo: string;
  main: string;
  repository: string;
  slots: string;
  /// The machines its checks may run on, ticked.
  runners: string[];
}

/// The projects added on the page, in the order they were added.
export function addedProjects(draft: Draft): Added[] {
  const ids = new Set<number>();
  for (const key of Object.keys(draft)) {
    const id = /^new\.(\d+)\./.exec(key);
    if (id !== null) ids.add(Number(id[1]));
  }
  // default: a field of an added project that the draft has not is empty.
  const text = (id: number, field: AddedField) => draft[addedKey(id, field)] ?? '';
  return [...ids]
    .sort((a, b) => a - b)
    .map((id) => ({
      id,
      name: text(id, 'name'),
      repo: text(id, 'repo'),
      main: text(id, 'main'),
      repository: text(id, 'repository'),
      slots: text(id, 'slots'),
      // default: a list of machines that is no list holds none ticked, and the box says so.
      runners: namesOf(text(id, 'runners')) ?? [],
    }));
}

/// The draft with one more project added: every field given, so that it stands in the draft whatever is typed in it.
export function withAdded(draft: Draft, machines: string[]): Draft {
  const id = addedProjects(draft).reduce((most, a) => Math.max(most, a.id), 0) + 1;
  return {
    ...draft,
    [addedKey(id, 'name')]: '',
    [addedKey(id, 'repo')]: '',
    [addedKey(id, 'main')]: 'main',
    [addedKey(id, 'repository')]: '',
    [addedKey(id, 'slots')]: '1',
    [addedKey(id, 'runners')]: JSON.stringify(machines),
  };
}

/// The draft without the added project of this number.
export function withoutAdded(draft: Draft, id: number): Draft {
  return Object.fromEntries(Object.entries(draft).filter(([key]) => !key.startsWith(`${ADDED}${id}.`)));
}

/// The draft without any added project: they were saved.
export function withoutAnyAdded(draft: Draft): Draft {
  return Object.fromEntries(Object.entries(draft).filter(([key]) => !isAddedKey(key)));
}

/// An added project's slots as a control takes them: no key of the file, so that they stand as not saved; the engine's least
/// of slots is the project's too.
export function addedSlots(a: Added, least: number | undefined): Changeable {
  return {
    key: addedKey(a.id, 'slots'),
    change: { kind: 'count' },
    value: '',
    running: null,
    leftOut: true,
    ...(least === undefined ? {} : { least }),
  };
}

/// What is still to be given of an added project: its name, its checkout and its repository on GitHub, where it has none.
export function lacks(a: Added): string[] {
  const words = SETTINGS_PROJECT_WORDS;
  return [
    ...(a.name.trim() === '' ? [words.needName] : []),
    ...(a.repo.trim() === '' ? [words.needCheckout] : []),
    ...(a.repository.trim() === '' ? [words.needRepository] : []),
  ];
}

/// What is wrong with what was typed of the projects added, one line for each: a name the file has already or another
/// added has, a text of more than one line, a repository that is not owner/name, slots that are no whole number or fewer
/// than the engine takes. What is not given yet is said by [`lacks`].
export function addedProblems(added: Added[], existing: string[], least: number | undefined): string[] {
  const words = SETTINGS_PROJECT_WORDS;
  const problems: string[] = [];
  const taken = [...existing];
  for (const a of added) {
    const name = a.name.trim();
    if (name !== '') {
      if (taken.includes(name)) problems.push(words.problemName(name));
      taken.push(name);
    }
    for (const [field, text] of [['name', a.name], ['checkout', a.repo], ['repository', a.repository]] as const) {
      if (/[\n\r]/.test(text)) problems.push(words.problemLine(field));
    }
    const repository = a.repository.trim();
    if (repository !== '' && !/^[\w.-]+\/[\w.-]+$/.test(repository)) problems.push(words.problemRepository(repository));
    if (a.main.trim() === '' || /[\n\r]/.test(a.main)) problems.push(words.problemMain);
    const slots = Number(a.slots);
    if (!/^\d+$/.test(a.slots.trim()) || (least !== undefined && slots < least)) {
      problems.push(words.problemSlots(a.slots, least));
    }
  }
  // Two projects added with the same fault say it once: the line names what is wrong, and the list is keyed by it.
  return [...new Set(problems)];
}

/// The changes not saved that the projects added are: one each.
export function addedPendings(added: Added[]): Pending[] {
  return added.map((a) => {
    const lack = lacks(a);
    const label = SETTINGS_PROJECT_WORDS.newProject(a.name.trim());
    return {
      key: `${ADDED}${a.id}`,
      label,
      from: null,
      to: a.repo.trim(),
      ...(lack.length === 0 ? {} : { missing: `${label} ${SETTINGS_PROJECT_WORDS.needs(lack)}` }),
    };
  });
}

/// What a save sends of the projects added: the keys of each as the file writes them, in one change.
export function addedSets(added: Added[]): { key: string; value: string | number | string[] }[] {
  return added.flatMap((a) => {
    const at = `projects.${keyText(a.name.trim())}`;
    return [
      { key: `${at}.repo`, value: a.repo.trim() },
      { key: `${at}.main`, value: a.main.trim() },
      { key: `${at}.slots`, value: Number(a.slots) },
      { key: `${at}.github.repository`, value: a.repository.trim() },
      { key: `${at}.github.runners`, value: a.runners },
    ];
  });
}

/// The machines the projects' checks run on, as columns: `github`, then each machine the file's lists of the projects name,
/// in the order they first stand. The file's values, not the draft's, so that a column does not come and go as a box is
/// ticked. (A machine `machines.engine_only` names is one some project lists: the engine refuses the file otherwise.)
export function machinesOf(keys: Changeable[]): string[] {
  const machines = ['github'];
  for (const c of keys) {
    if (!c.key.startsWith('projects.') || !c.key.endsWith('.github.runners')) continue;
    // default: a list of the file that is no list of names names no machine.
    for (const machine of namesOf(c.value) ?? []) if (!machines.includes(machine)) machines.push(machine);
  }
  return machines;
}

/// The list of machines a project's checks run on, as the draft holds it, with this machine ticked or not: the machines
/// still ticked in the file's order, those ticked since after them in the order of the columns; the file's own value where
/// that is the list it already has.
export function tickedRunners(c: Changeable, value: string, machine: string, on: boolean, columns: string[]): string {
  // default: a value that is no list of names holds none ticked.
  const now = (namesOf(value) ?? []).filter((m) => m !== machine);
  const wanted = on ? [...now, machine] : now;
  // default: a value of the file that is no list of names holds none.
  const file = namesOf(c.value) ?? [];
  const next = [...file.filter((m) => wanted.includes(m)), ...columns.filter((m) => wanted.includes(m) && !file.includes(m))];
  return JSON.stringify(next) === JSON.stringify(file) ? c.value : JSON.stringify(next);
}

/// The least a project's slots may be, as the engine's table gives it of the keys the file has; none where the file names
/// no project.
export function slotsLeast(keys: Changeable[]): number | undefined {
  return keys.find((c) => /^projects\..+\.slots$/.test(c.key))?.least;
}

/// An account as the accounts' page lists it.
type Account = AccountsPage['accounts'][number];

/// The prefix of the draft's keys of an account's usage ceiling, which is no key of the file but the engine's own
/// state: a save gives each to the engine. After it come the account's name, when it was added (so that an account
/// removed and added again under the same name has none of the old one's), and the window, joined by dots, which no
/// name of an account holds.
const CEILING = 'ceiling.';

export const ceilingKey = (account: Pick<Account, 'name' | 'added'>, window: string) =>
  `${CEILING}${account.name}.${account.added}.${window}`;

/// Whether a key of the draft is of an account's usage ceiling.
export const isCeilingKey = (key: string) => key.startsWith(CEILING);

/// The ceiling saved of an account's window as its box shows it: the percentage, or empty where none is set.
export function savedCeiling(a: Account, window: string): string {
  const saved = a.ceilings?.find((c) => c.window === window)?.percent;
  return saved === undefined ? '' : String(saved);
}

/// A ceiling as typed, as the engine is sent it: none where the box is empty, which clears it, and the percentage where
/// it is a number from 0 to 100; undefined where it is neither.
export function ceilingPercent(typed: string): number | null | undefined {
  const text = typed.trim();
  if (text === '') return null;
  return /^\d+(\.\d+)?$/.test(text) && Number(text) <= 100 ? Number(text) : undefined;
}

/// The extra weekly reading stays in the usage details without adding a second empty box beside the weekly ceiling.
/// Keep every saved or drafted ceiling so the owner can still change or clear it.
export function ceilingWindows(a: Account, draft: Draft): string[] {
  const prefix = ceilingKey(a, '');
  const typed = Object.keys(draft).filter((key) => key.startsWith(prefix)).map((key) => key.slice(prefix.length));
  // default: an account with no saved ceilings adds no windows to those its service named.
  const saved = (a.ceilings ?? []).map((c) => c.window);
  const reported = a.usage.windows.map((w) => w.name).filter((name) => name !== 'seven_day_overage_included');
  return [...new Set([...reported, ...saved, ...typed])];
}

/// A usage ceiling changed and not saved: its key in the draft, its account and window, and the ceiling saved and as
/// typed, each as its box shows it (empty where none is set).
export interface CeilingChange {
  key: string;
  account: string;
  window: string;
  saved: string;
  typed: string;
}

/// The usage ceilings changed of the accounts the page lists, in the order of the accounts and of each one's windows;
/// none before the accounts are read.
export function ceilingChanges(draft: Draft, accounts: AccountsPage | null): CeilingChange[] {
  if (accounts === null) return [];
  return accounts.accounts.flatMap((a) =>
    ceilingWindows(a, draft).flatMap((window) => {
      const key = ceilingKey(a, window);
      const typed = draft[key];
      const saved = savedCeiling(a, window);
      return typed === undefined || typed === saved ? [] : [{ key, account: a.name, window, saved, typed }];
    }),
  );
}

/// Of a draft, the ceilings still changed against the accounts as the engine holds them now: a ceiling of an account
/// the page no longer lists, or whose value is now the one saved, is no longer a change. Before the accounts are read,
/// every ceiling typed stays.
export function ceilingsStillChanged(draft: Draft, accounts: AccountsPage | null): Draft {
  if (accounts === null) return draft;
  const changed = new Set(ceilingChanges(draft, accounts).map((c) => c.key));
  return Object.fromEntries(Object.entries(draft).filter(([key]) => !isCeilingKey(key) || changed.has(key)));
}

/// The changes not saved that the ceilings changed are: each named by its account and window, from the ceiling saved to
/// the one typed, `none` where there is none.
export function ceilingPendings(changes: CeilingChange[]): Pending[] {
  const said = (text: string) => (text.trim() === '' ? SETTINGS_ACCOUNT_WORDS.noCeiling : `${text.trim()}%`);
  return changes.map((c) => ({
    key: c.key,
    label: SETTINGS_ACCOUNT_WORDS.ceilingName(c.account, c.window),
    from: said(c.saved),
    to: said(c.typed),
  }));
}

/// What is wrong with the ceilings typed, one line for each: a ceiling that is no percentage from 0 to 100.
export function ceilingProblems(changes: CeilingChange[]): string[] {
  return changes
    .filter((c) => ceilingPercent(c.typed) === undefined)
    .map((c) => SETTINGS_ACCOUNT_WORDS.ceilingWrong(c.account, c.window));
}
