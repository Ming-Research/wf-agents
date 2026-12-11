// The Settings view: the installation's settings as their file writes them, key by key. First what the page changes
// (the language the owner reads, the agents' program the rounds run with, each program's command, its model for each level
// and the context at which it compacts a session of the level, the prices of each model of a program that reports no
// cost of its rounds, and the highest level an item may be at and the highest one round may run at), each as a box; the
// program may be any the engine knows, and choosing one the file gives no table of opens the keys of its table to be
// written with it, with a note of when the choice takes effect and what the accounts do then; and the
// accounts the agents run under, which are the engine's own state and change at once; then what only the file changes,
// table by table, each key with its value as written. Beside a value the engine runs at another, which it does until it
// starts again, since it reads the file as it starts, is the value it runs with; but a project's slots, which a save
// gives the engine at once.
// Save, the one action the view is for, writes what changed into the file, its comments and layout kept, and commits
// it where the file's directory keeps it in git; what the engine would refuse is refused before anything is written,
// in the engine's words. What the owner typed and did not save is kept in the browser, key by key, through a reload, a
// read of the file anew and a save refused. After the installation's, a section for each project: what the page
// changes of it, its slots, how many rounds of its works run at once, as a box beside the project; its tables of the
// file; then its own declaration, which the page does not change, as the engine holds it. Last, once the file is read
// or could not be, the accent the page is drawn in, which is no setting of the file: kept in this browser as light or
// dark is, and taken as it is picked.

import { type CSSProperties, type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from 'react';

import {
  accentNow,
  DEFAULT_ACCENT,
  type Meaning,
  pickAccent,
  PRESETS,
  type Refusal,
  tones,
  useAccent,
} from '../accent';
import { Button, Coded, PanelPart, ReadFailed, Switch } from '../parts';
import { useChanges, useReading } from '../works/source';
import { useNow } from '../works/marks';
import { clock, duration, fullTime, readAgainWords, SETTINGS_ACCOUNT_WORDS, SETTINGS_PROGRAM_WORDS } from '../works/words';
import {
  type AccountAsked,
  type AccountDone,
  type AccountMove,
  type AccountsPage,
  type AccountUsage,
  type Change,
  type ProgramFacts,
  type ProjectSettings,
  type Saved,
  type SettingsPage,
  type SettingsTable,
  useSystemSource,
} from './api';
import { ViewTable } from './parts';

/// A key the page changes: its tables and itself joined by dots, what it may be, and its value as the box shows it.
interface Changeable {
  key: string;
  change: Change;
  /// The value as written, or as the engine runs with it where the file leaves it out.
  value: string;
  /// The value the engine runs with, where it is not the one written.
  running: string | null;
  /// Whether the file leaves it out.
  leftOut: boolean;
  /// When a change of it takes effect, as the engine says: absent for a key the page opens beside one typed.
  takes?: 'atOnce' | 'atStart';
  /// Whether the page opened it beside a key typed, which is written with it: a price of a model a level is changed to
  /// that the file gives no price of ([`opened`]), or a key of a table the file gives none of ([`fresh`]).
  opened?: boolean;
  /// The project whose table holds it, by the project's name: it is shown in the project's section, beside the project;
  /// none for a key of the installation's own tables.
  project?: string;
  /// The agents' program whose table the file gives none of, where this is a key of that table: it is shown and written
  /// only while that program is the one chosen.
  program?: string;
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
                // default: a key the file leaves out has in its box what runs, or nothing; `leftOut` and `running` go
                // with it, so nothing is said as written that is not.
                value: unquoted(k.written ?? k.running ?? ''),
                running: k.running,
                leftOut: k.written === null,
                ...(k.takes === undefined ? {} : { takes: k.takes }),
                ...(project === undefined ? {} : { project }),
              },
            ],
      ),
    );
  return [...of(page.tables), ...page.projects.flatMap((p) => of(p.tables, p.name))];
}

/// A key as TOML writes it in a dotted key: bare where it may be, else quoted, as the engine writes it.
function keyText(key: string): string {
  return /^[A-Za-z0-9_-]+$/.test(key) ? key : JSON.stringify(key);
}

/// The three prices of a model, as the file writes them under its program's table.
const PRICES = ['input', 'cached', 'output'] as const;

/// The keys of the table of each agents' program the engine knows and the file gives none of, after those of the file: its
/// command, which starts as the program's name, and the model and the context of each level, to be written with the
/// program once it is chosen. The prices of the models are opened beside the models ([`opened`]).
export function fresh(keys: Changeable[], levels: string[], programs: ProgramFacts[]): Changeable[] {
  const out = [...keys];
  for (const p of programs.filter((p) => !p.tabled)) {
    const own = (key: string, change: Change, value: string): Changeable => ({
      key: `agents.programs.${p.name}.${key}`,
      change,
      value,
      running: null,
      leftOut: true,
      opened: true,
      program: p.name,
    });
    out.push(own('command', { kind: 'name' }, p.name));
    for (const level of levels) out.push(own(`models.${level}`, { kind: 'name' }, ''));
    for (const level of levels) out.push(own(`compact_at.${level}`, { kind: 'count' }, ''));
  }
  return out;
}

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
        program: c.program,
      });
    }
  }
  return out;
}

/// What a key may be one of: the levels the file names and the agents' programs the engine knows.
type Named = { levels: string[]; programs: string[] };

/// The values a key that is one of what the file names may take, picked in a select; none for a key typed in a box.
export function choicesOf(c: Changeable, named: Named): string[] | null {
  switch (c.change.kind) {
    case 'level':
      return named.levels;
    case 'program':
      return named.programs;
    default:
      return null;
  }
}

/// Why a value typed is not of the key's kind, as the route refuses it; none where it is. What the engine refuses of a
/// value of the right kind, such as no slots at all, its own reading of the file refuses as the change is saved.
export function problem(c: Changeable, value: string, named: Named): string | null {
  switch (c.change.kind) {
    case 'name':
      return value.trim() !== '' && !/[\n\r]/.test(value) ? null : `${c.key} is a name on one line`;
    case 'count':
      return /^\d+$/.test(value) ? null : `${c.key} is a whole number`;
    case 'level':
      return named.levels.includes(value) ? null : `${c.key} is one of the levels: ${named.levels.join(', ')}`;
    case 'program':
      return named.programs.includes(value)
        ? null
        : `${c.key} is one of the agents' programs the engine knows: ${named.programs.join(', ')}`;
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
function namesOf(text: string): string[] | null {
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
function sent(c: Changeable, text: string): string | number | string[] {
  if (numeric(c)) return Number(text);
  // default: a text that is no list of names is a problem the page shows and the save refuses, so only a list reaches here.
  if (c.change.kind === 'names') return namesOf(text) ?? [];
  return text.trim();
}

/// Whether a key's value is sent as a number.
const numeric = (c: Changeable) => c.change.kind === 'count' || c.change.kind === 'price' || c.change.kind === 'dollars';

/// What the owner typed and did not save: each key the owner changed, with its value as typed.
type Draft = Record<string, string>;

const DRAFT = 'settings-draft';

function keptDraft(): Draft {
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

function keepDraft(draft: Draft) {
  try {
    if (Object.keys(draft).length === 0) localStorage.removeItem(DRAFT);
    else localStorage.setItem(DRAFT, JSON.stringify(draft));
  } catch { // default: a browser that refuses the draft keeps it for this page only
    // Kept for this page only.
  }
}

/// Of a draft, the keys still changed against the file as it is now: a key the file no longer has, or whose value the
/// file now has, is no longer a change.
function stillChanged(draft: Draft, keys: Changeable[]): Draft {
  return Object.fromEntries(Object.entries(draft).filter(([key, v]) => keys.some((c) => c.key === key && c.value !== v)));
}

/// What a request said: done, with what, or refused, with why.
type Said = { ok: true; saved: Saved; keys: string[] } | { ok: false; why: string } | null;

/// Whether the engine takes a key's saved value at once, as it says of the key; every other key waits for the engine to
/// start again.
export const atOnce = (c: Changeable) => c.takes === 'atOnce';

/// What a save says of when the engine takes what it saved, by the keys it set.
function takes(keys: string[], all: Changeable[]): string {
  const now = keys.filter((key) => all.some((c) => c.key === key && atOnce(c)));
  if (now.length === 0) return 'The engine takes it as it starts again.';
  return now.length === keys.length
    ? 'The engine runs with it now.'
    : 'The engine runs with the slots now, and takes the rest as it starts again.';
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function SettingsView() {
  const source = useSystemSource();
  const load = useCallback(() => source.loadSettings(), [source]);
  const { value: page, failed, read } = useReading(load);
  const [said, setSaid] = useState<Said>(null);
  if (page === null) {
    // While the file is read, the accent waits with the rest, so that it does not stand first and then move.
    return failed ? (
      <>
        <p className="message">The page could not read the settings: {failed}</p>
        <main className="view-page">
          <AccentPart />
        </main>
      </>
    ) : (
      <p className="message muted">Reading the settings</p>
    );
  }
  return <SettingsForm page={page} failed={failed} said={said} onSaid={setSaid} reread={read} />;
}

function SettingsForm({ page, failed, said, onSaid, reread }: {
  page: SettingsPage;
  failed: string | null;
  said: Said;
  onSaid: (said: Said) => void;
  reread: () => void;
}) {
  const source = useSystemSource();
  const written = useMemo(() => changeables(page), [page]);
  // The keys of the tables of the programs the file gives none of come after the file's. What was typed in them is kept
  // whichever program is chosen, but they are shown and written only while their program is.
  const candidates = useMemo(() => fresh(written, page.levels, page.programs), [written, page.levels, page.programs]);
  const priced = useMemo(() => page.programs.filter((p) => p.priced).map((p) => p.name), [page.programs]);
  const named = useMemo(
    () => ({ levels: page.levels, programs: page.programs.map((p) => p.name) }),
    [page.levels, page.programs],
  );
  // What was typed is kept as it was typed, the file read anew under it: each key it changes stays changed. The keys a
  // model typed opens are among the keys while it stays typed.
  const [typed, setTyped] = useState<Draft>(keptDraft);
  // default: a key not typed has the value the file gives it.
  const keys = useMemo(() => opened(candidates, (c) => typed[c.key] ?? c.value, priced), [candidates, typed, priced]);
  const values = useMemo(() => stillChanged(typed, keys), [typed, keys]);
  const [sending, setSending] = useState(false);
  useEffect(() => keepDraft(values), [values]);
  // default: a key not typed has the value the file gives it.
  const valueOf = (c: Changeable) => values[c.key] ?? c.value;
  const set = (key: string, value: string) => {
    const draft = { ...values, [key]: value };
    // default: a key not typed has the value the file gives it.
    const next = stillChanged(draft, opened(candidates, (c) => draft[c.key] ?? c.value, priced));
    setTyped(next);
    keepDraft(next);
  };
  const program = keys.find((c) => c.key === PROGRAM);
  const chosen = program === undefined ? null : valueOf(program);
  // default: where nothing says another, the engine runs the program the file names.
  const running = program === undefined ? null : unquoted(program.running ?? program.value);
  const shown = keys.filter((c) => c.program === undefined || c.program === chosen);
  const changed = shown.filter((c) => c.opened === true || valueOf(c) !== c.value);
  const problems = changed.map((c) => problem(c, valueOf(c), named)).filter((p): p is string => p !== null);
  const chosenFacts = page.programs.find((p) => p.name === chosen);
  const notCommitted = page.git !== null && !page.git.committed;
  const why =
    changed.length === 0
      ? 'Nothing is changed yet'
      : problems.length > 0
        ? 'A value is not one the key may have'
        : notCommitted
          ? `${page.file} has changes not committed in its directory: commit them or drop them first`
          : sending
            ? 'Saving'
            : undefined;
  const save = () => {
    if (why !== undefined) return;
    setSending(true);
    onSaid(null);
    source
      .saveSettings({
        base: page.base,
        set: changed.map((c) => ({ key: c.key, value: sent(c, valueOf(c)) })),
      })
      // default: a refused save is said by `onSaid({ ok: false, .. })`.
      .then(
        (saved) => {
          const left = Object.fromEntries(Object.entries(values).filter(([key]) => !changed.some((c) => c.key === key)));
          setTyped(left);
          keepDraft(left);
          onSaid({ ok: true, saved, keys: changed.map((c) => c.key) });
        },
        // Refused, what was typed stays, and the file is read anew: where it changed since, the change is made on it.
        (e: unknown) => onSaid({ ok: false, why: message(e) }),
      )
      .finally(() => {
        setSending(false);
        reread();
      });
  };
  const fileOnly = page.tables
    .map((t) => ({ ...t, keys: t.keys.filter((k) => k.change === null) }))
    .filter((t) => t.keys.length > 0);
  // default: `split` gives at least one part, so `pop` gives the file's name; the whole text is for the type only.
  const fileName = page.file.split('/').pop() ?? page.file;
  return (
    <>
      <div className="view-line">
        <span className="view-name">Settings</span>
        <span className="view-facts mono" title={page.file}>
          {page.file}
        </span>
        <span className="view-end">
          {page.git !== null && (
            <span className={notCommitted ? 'warn-text small' : 'muted small'} title="How the file's directory keeps it in git">
              git {page.git.committed ? 'committed' : 'changes not committed'}
            </span>
          )}
          {/* default: `why` is the hint of a button: with none, the button says what it does. */}
          <Button disabled={why !== undefined} title={why ?? 'Write what changed into the file'} onClick={save}>
            Save
          </Button>
        </span>
      </div>
      {failed !== null && (
        <ReadFailed>{readAgainWords('settings', failed)}</ReadFailed>
      )}
      <main className="view-page">
        {page.unreadable !== null && (
          <p className="failed view-fault" role="alert">
            The file does not read as settings: {page.unreadable}
          </p>
        )}
        <PanelPart label="Changed here">
          <ViewTable heads={['Key', 'Value', 'The engine runs with']} label="The settings the page changes">
            {shown
              .filter((c) => c.project === undefined)
              .map((c) => (
                <KeyRow
                  key={c.key}
                  c={c}
                  value={valueOf(c)}
                  choices={choicesOf(c, named)}
                  title={rangeOf(c, page.programs)}
                  onChange={(v) => set(c.key, v)}
                />
              ))}
          </ViewTable>
          {problems.length > 0 && (
            <ul className="failed" role="alert">
              {problems.map((p) => (
                <li key={p}>{p}</li>
              ))}
            </ul>
          )}
          {said !== null &&
            (said.ok ? (
              <p className="said" role="status">
                Saved: <span className="mono">{said.saved.said}</span>
                {said.saved.committed ? ', and committed' : ''}. {takes(said.keys, keys)}
              </p>
            ) : (
              <p className="failed" role="alert">
                Refused: {said.why}
              </p>
            ))}
          {chosen !== null && running !== null && chosen !== running && (
            <p className="small program-note">
              <Coded text={SETTINGS_PROGRAM_WORDS.takesEffect(chosen, running, chosenFacts?.logins === true)} />
            </p>
          )}
          <h4 className="view-sub label">The accounts the agents run under</h4>
          <Accounts />
        </PanelPart>
        <PanelPart label={`Changed in ${fileName} only`}>
          {fileOnly.map((t) => (
            <FileTable key={t.name} table={t} />
          ))}
        </PanelPart>
        {page.projects.map((p) => (
          <ProjectPart
            key={p.name}
            project={p}
            file={fileName}
            declarationFile={page.declarationFile}
            changed={keys
              .filter((c) => c.project === p.name)
              .map((c) => (
                <KeyRow key={c.key} c={c} value={valueOf(c)} choices={choicesOf(c, named)} onChange={(v) => set(c.key, v)} />
              ))}
          />
        ))}
        <AccentPart />
      </main>
    </>
  );
}

/// A row of a key the page changes: the key, the box its value is typed or picked in, and what the engine runs with,
/// beside which the page says whether a save gives it to the engine at once.
function KeyRow({ c, value, choices, title, onChange }: {
  c: Changeable;
  value: string;
  choices: string[] | null;
  title?: string;
  onChange: (value: string) => void;
}) {
  return (
    <tr>
      <td className="mono">{c.key}</td>
      <td>
        <ValueBox c={c} value={value} choices={choices} title={title} onChange={onChange} />
      </td>
      <td
        className="mono muted"
        title={
          atOnce(c)
            ? 'The engine runs with this now: a save here gives it at once'
            : 'The engine reads the file as it starts, and runs with what it read until it starts again'
        }
      >
        {/* default: a key the engine runs as the file says is blank in the column of what runs. */}
        {c.running ?? ''}
        {c.opened === true
          ? c.program === undefined
            ? 'written with the model'
            : SETTINGS_PROGRAM_WORDS.writtenWithChoice
          : c.leftOut && ' · left out of the file'}
      </td>
    </tr>
  );
}

/// The key of the agents' program the rounds run with.
const PROGRAM = 'agents.program';

/// What a box of the context at which a session is compacted says of what its program takes, on pointing at it; none for
/// any other key.
function rangeOf(c: Changeable, programs: ProgramFacts[]): string | undefined {
  const at = /^agents\.programs\.([^.]+)\.compact_at\.[^.]+$/.exec(c.key);
  const facts = at === null ? undefined : programs.find((p) => p.name === at[1]);
  return facts === undefined ? undefined : SETTINGS_PROGRAM_WORDS.contextRange(facts.name, ...facts.compactRange);
}

/// The box a key's value is typed in, or the select it is picked in among `choices`.
function ValueBox({ c, value, choices, title, onChange }: {
  c: Changeable;
  value: string;
  choices: string[] | null;
  title?: string;
  onChange: (value: string) => void;
}) {
  if (choices !== null) {
    return (
      <select className="select mono" aria-label={c.key} value={value} onChange={(e) => onChange(e.target.value)}>
        {!choices.includes(value) && <option value={value}>{value === '' ? 'left out' : value}</option>}
        {choices.map((l) => (
          <option key={l} value={l}>
            {l}
          </option>
        ))}
      </select>
    );
  }
  return (
    <input
      className="field mono"
      aria-label={c.key}
      title={title}
      inputMode={
        c.change.kind === 'count' ? 'numeric' : c.change.kind === 'price' || c.change.kind === 'dollars' ? 'decimal' : undefined
      }
      value={value}
      onChange={(e) => onChange(e.target.value)}
    />
  );
}

/// A table of the file, by its header, each key with its value as written; a key the file leaves out has the value
/// the engine runs with, and says it is left out.
function FileTable({ table }: { table: SettingsTable }) {
  return (
    <section className="file-table">
      <h4 className="view-sub mono">
        {table.name === '' ? 'top level' : `[${table.name}]`}
        {table.leftOut && <span className="muted"> left out</span>}
      </h4>
      <dl className="pairs view-pairs">
        {table.keys.map((k) => (
          <div key={k.key} className="pair">
            <dt className="mono">{k.key}</dt>
            <dd className="mono value-written">
              {/* default: a key the file leaves out says so. */}
              {k.written ?? <span className="muted">left out</span>}
              {k.running !== null && (
                <span
                  className="muted"
                  title="The engine reads the file as it starts, and runs with what it read until it starts again"
                >
                  {' '}
                  · runs with {k.running}
                </span>
              )}
            </dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/// A project's section, named by the project: the rows of what the page changes of it, its slots, beside the project;
/// what the installation's file holds of it, the rest of its tables, table by table as the file's other tables are shown;
/// then, under the name of the file it declares itself in, its declaration as the engine goes on with it, read from the
/// project's main as it started or as main last moved, table by table, each key with its value as written; or why the
/// engine holds the project, in the engine's words; or that the engine read none, the file not naming the project as it
/// started.
function ProjectPart({ project: p, file, declarationFile, changed }: {
  project: ProjectSettings;
  /// The name of the installation's file.
  file: string;
  declarationFile: string;
  /// The rows of the keys of the project's tables the page changes.
  changed: ReactNode[];
}) {
  const d = p.declaration;
  const fileOnly = p.tables
    .map((t) => ({ ...t, keys: t.keys.filter((k) => k.change === null) }))
    .filter((t) => t.keys.length > 0);
  return (
    <PanelPart
      label={
        <span>
          Project <span className="mono">{p.name}</span>
        </span>
      }
    >
      {changed.length > 0 && (
        <>
          <h4 className="view-sub label">Changed here</h4>
          <ViewTable heads={['Key', 'Value', 'The engine runs with']} label={`The settings of ${p.name} the page changes`}>
            {changed}
          </ViewTable>
        </>
      )}
      {fileOnly.length > 0 && (
        <>
          <h4 className="view-sub label">Changed in {file} only</h4>
          {fileOnly.map((t) => (
            <FileTable key={t.name} table={t} />
          ))}
        </>
      )}
      <h4
        className="view-sub label"
        title={
          d.kind === 'read'
            ? `The engine read it from ${d.at} as it started or as main last moved, and runs with it until main gains one it can use`
            : "The engine reads it from the project's main as it starts and again as main moves, and runs with the last it could use"
        }
      >
        Changed in {declarationFile} only
      </h4>
      {d.kind === 'read' ? (
        d.tables.map((t) => <FileTable key={t.name} table={t} />)
      ) : d.kind === 'held' ? (
        <p className="failed">Held, its works paused until the engine starts with its declaration mended: {d.why}</p>
      ) : (
        <p className="muted">
          Not read: the engine reads a project's declaration as it starts, and the file did not name this project then.
        </p>
      )}
    </PanelPart>
  );
}

/// A name the owner gives an account: small letters, digits and dashes, beginning with a letter or a digit.
const NAME = /^[a-z0-9][a-z0-9-]*$/;

const ACCOUNT_DRAFT = 'settings-account-draft';

function keptName(): string {
  try {
    // default: no name kept is the empty name.
    return localStorage.getItem(ACCOUNT_DRAFT) ?? '';
  } catch { // default: a name kept that cannot be read is the empty name
    return '';
  }
}

const DAY = 24 * 60 * 60 * 1000;

/// From how long before its token ends a row says so.
const ENDING = 30 * DAY;

/// What the form says of signing in an account of a login: the command, with the name typed where the program's own
/// command takes one (a placeholder until the name is one), each command between backticks to copy.
function loginSaying(command: string, typed: string): string {
  const named = NAME.test(typed) ? typed : '<name>';
  return `To add an account signed in as you sign in to the program, run \`${command.replaceAll('{name}', named)}\` in a terminal, sign in there, then add it by the same name.`;
}

/// The words the row of an account of a login says of what it costs and how it stays signed in, on pointing.
const LOGIN_WORDS =
  "A login: the program keeps its own sign-in, which it renews itself. What its calls cost is counted at API prices, as for a token, not at what the subscription takes.";

/// When a usage limit resets, from now: how long until it does and the time it does, `resets in 2d 5h (11-22 16:00)`,
/// since the owner chooses the account by how soon its limit frees it; once the time has passed, the time it reset.
function resetsWords(resets: number, now: number): string {
  return resets > now ? `resets in ${duration(resets - now)} (${clock(resets)})` : `reset ${clock(resets)}`;
}

/// What the last act on an account came to, in words: done, or not, as when the engine refused it, in its words.
type AccountSaid = { ok: boolean; words: string } | null;

/// The accounts the agents run under, as the engine holds them, of every program: each by its name, with the program it
/// was added for where there is more than one, and its usage, which the owner chooses the account by ([`UsageCell`]),
/// counted down to its resets as the view stays open; the one in use marked, each other of the program the engine runs
/// with Use, which takes it at once, and Remove, asked once beside it. An account is added for the program the owner
/// picks (the choice stands where more than one program may have accounts, and starts at the program the engine runs),
/// by its name and its token, which the engine checks with that program before it keeps it; how to get a token is said
/// under the form in the words of the picked program, each command in them to copy. Where the picked program has
/// accounts that are a login (the program keeps its own sign-in in a directory of the account's own), the form also says
/// the command that signs it in under the name typed, and adds the account once it is signed in. The name box keeps
/// what was typed through a reload; the token box keeps nothing. With no account in use, one line says that no agent's round runs until one is. As the view opens, the
/// engine looks under the accounts it has not heard of lately, and the view reads the accounts again each time the
/// engine says they changed.
function Accounts() {
  const source = useSystemSource();
  const load = useCallback(() => source.loadAccounts(), [source]);
  const { value: page, failed, read } = useReading(load);
  // A look spends a short request under each account not heard of lately; reading the accounts spends nothing. A
  // refused look is said, so that usage not looked at is not taken for the latest.
  const [lookRefused, setLookRefused] = useState<string | null>(null);
  useEffect(() => {
    // default: a refused look is said by `setLookRefused`.
    source.look().then(
      () => setLookRefused(null),
      (e: unknown) => setLookRefused(message(e)),
    );
  }, [source]);
  useChanges((changed) => {
    if (changed.accounts) read();
  }, read);
  // The account whose removal is asked, and what is on its way: an act on an account, by its name.
  const [asking, setAsking] = useState<string | null>(null);
  const [busy, setBusy] = useState<AccountAsked | null>(null);
  const [said, setSaid] = useState<AccountSaid>(null);
  const [name, setName] = useState(keptName);
  // The token is held while the page is open, and written nowhere.
  const [token, setToken] = useState('');
  // The program the account to add is for, where the owner picked one; else the program the engine runs.
  const [picked, setPicked] = useState<string | null>(null);
  // The engine's time as it answered, carried on by the browser's clock, so that how long until a limit resets counts
  // down while the view is open.
  const ticking = useNow(page !== null);
  const [answered, setAnswered] = useState({ page, at: Date.now() });
  if (answered.page !== page) setAnswered({ page, at: Date.now() });
  if (page === null) {
    return failed ? (
      <p className="failed">The accounts could not be read: {failed}</p>
    ) : (
      <p className="muted">Reading the accounts</p>
    );
  }
  const now = page.now + Math.max(0, ticking - answered.at);
  const typed = name.trim();
  const named = page.accounts.some((a) => a.name === typed);
  const typeName = (v: string) => {
    setName(v);
    try {
      if (v === '') localStorage.removeItem(ACCOUNT_DRAFT);
      else localStorage.setItem(ACCOUNT_DRAFT, v);
    } catch { // default: a browser that refuses the name keeps it for this page only
      // Kept for this page only.
    }
  };
  const ask = (asked: AccountAsked, done: (answer: AccountDone) => { ok: boolean; words: string }) => {
    if (busy !== null) return;
    setBusy(asked);
    setSaid(null);
    source
      .account(asked)
      // default: a refused act is said as `Refused: ..`.
      .then(
        (answer) => {
          setSaid(done(answer));
          if (asked.kind === 'add' || asked.kind === 'addLogin') {
            setToken('');
            typeName('');
          }
        },
        (e: unknown) => setSaid({ ok: false, words: `Refused: ${message(e)}` }),
      )
      .finally(() => {
        setBusy(null);
        setAsking(null);
        read();
      });
  };
  const programs = page.programs;
  const program =
    // default: where the owner picked none, or the one picked is no longer offered, the account is added for the program
    // the engine runs, else the first offered.
    programs.find((p) => p.name === picked) ?? programs.find((p) => p.name === page.inUseProgram) ?? programs[0];
  // Where no program is offered nothing can be added: the form says so and its buttons are off, and this refuses the act.
  const add = () => {
    if (program === undefined) return;
    ask({ kind: 'add', program: program.name, name: typed, token: token.trim() }, (answer) => {
      if (!answer.atLimit) return { ok: true, words: `Added ${typed}.` };
      const now = page.now + Date.now() - answered.at;
      const resets = answer.resets === null ? '' : `, which ${resetsWords(answer.resets, now)}`;
      return { ok: true, words: `Added ${typed}: its token is at its usage limit${resets}.` };
    });
  };
  const addLogin = () => {
    if (program === undefined) return;
    ask({ kind: 'addLogin', program: program.name, name: typed }, (answer) => {
      if (!answer.atLimit) return { ok: true, words: `Added ${typed}.` };
      const now = page.now + Date.now() - answered.at;
      const resets = answer.resets === null ? '' : `, which ${resetsWords(answer.resets, now)}`;
      return { ok: true, words: `Added ${typed}: its login is at its usage limit${resets}.` };
    });
  };
  // default: with no program offered the choice shows none picked, as an empty box does.
  const picking = program?.name ?? '';
  const nameWhy =
    page.closed !== null
      ? page.closed
      : program === undefined
        ? SETTINGS_ACCOUNT_WORDS.noProgram
        : !NAME.test(typed)
        ? 'A name is small letters, digits and dashes, beginning with a letter or a digit'
        : named
          ? `An account named ${typed} is added already`
          : undefined;
  const why =
    // default: a name with no fault is no reason to refuse; the token's own checks come next.
    nameWhy ??
    (token.trim() === ''
      ? "Paste the account's token"
      : busy !== null
        ? 'An act on an account is on its way'
        : undefined);
  // default: a name with no fault is no reason to refuse; a login has no token to paste, so only an act on its way
  // holds it.
  const loginWhy = nameWhy ?? (busy !== null ? 'An act on an account is on its way' : undefined);
  const moving = page.movingOn;
  const setMoving = (on: boolean) =>
    ask({ kind: 'setMovingOn', on }, () => ({
      ok: true,
      words: on
        ? 'The engine moves to another account at a usage limit.'
        : 'The engine no longer moves to another account at a usage limit.',
    }));
  return (
    <>
      <div className="account-moving">
        <span className="muted">Move on at the limit</span>
        <Switch<'on' | 'off'>
          label="Move on at the limit"
          value={moving ? 'on' : 'off'}
          onChange={(v) => {
            if (busy === null && (v === 'on') !== moving) setMoving(v === 'on');
          }}
          choices={[
            {
              value: 'on',
              name: 'On',
              title:
                'When the account in use is at its usage limit, the engine checks the other accounts, takes the first ' +
                'that is well, and the agents go on under it, spending its usage and writing each session to its cache.',
            },
            {
              value: 'off',
              name: 'Off',
              title: 'The agents wait for the limit to reset, unless you take another account.',
            },
          ]}
        />
      </div>
      {page.accounts.length > 0 && (
        <ViewTable heads={['Account', 'Usage', '']} label="The accounts">
          {page.accounts.map((a) => (
            <AccountRow
              key={a.name}
              account={a}
              page={page}
              now={now}
              asking={asking === a.name}
              busy={busy !== null}
              onUse={() =>
                ask({ kind: 'take', name: a.name }, () => ({ ok: true, words: `The agents run under ${a.name}.` }))
              }
              onAsk={(yes) => setAsking(yes ? a.name : null)}
              onRemove={() =>
                ask({ kind: 'remove', name: a.name }, (answer) =>
                  answer.notLetGo === null
                    ? { ok: true, words: `Removed ${a.name}.` }
                    : {
                        ok: false,
                        words:
                          `Removed ${a.name}, but ${a.login ? 'its sign-in is still in its login directory' : 'a token is still in the keychain'}, ` +
                          `and is let go of again at the next removal and as the engine starts: ${answer.notLetGo}`,
                      },
                )
              }
            />
          ))}
        </ViewTable>
      )}
      {page.moves.length > 0 && (
        <ViewTable heads={['Moved', 'From', 'To', 'Why']} label="The engine's moves">
          {page.moves.map((m) => (
            <MoveRow key={`${m.at}-${m.to}`} move={m} now={now} />
          ))}
        </ViewTable>
      )}
      {page.inUse === null && (
        <p className="warn-text small">No account is in use, and no agent's round runs until one is.</p>
      )}
      {lookRefused !== null && (
        <p className="failed small" role="alert">
          The usage was not looked at: {lookRefused}
        </p>
      )}
      <div className="account-add">
        {programs.length > 1 && (
          <>
            <label className="small muted" htmlFor="account-program">
              {SETTINGS_ACCOUNT_WORDS.programLabel}
            </label>
            <select
              id="account-program"
              className="select mono"
              title={SETTINGS_ACCOUNT_WORDS.programTitle}
              value={picking}
              onChange={(e) => setPicked(e.target.value)}
            >
              {programs.map((p) => (
                <option key={p.name} value={p.name}>
                  {p.name}
                </option>
              ))}
            </select>
          </>
        )}
        <label className="small muted" htmlFor="account-name">
          Name
        </label>
        <input id="account-name" className="field mono" value={name} onChange={(e) => typeName(e.target.value)} />
        <label className="small muted" htmlFor="account-token">
          Token
        </label>
        <input
          id="account-token"
          className="field mono"
          type="password"
          autoComplete="off"
          value={token}
          onChange={(e) => setToken(e.target.value)}
        />
        {/* default: `why` is the hint of a button: with none, the button says what it does. */}
        <Button disabled={why !== undefined} title={why ?? `Check the token and keep it for ${typed}`} onClick={add}>
          Add
        </Button>
      </div>
      {program !== undefined && (
        <p className="small">
          <Coded text={program.adding} />
        </p>
      )}
      {program !== undefined && program.login !== null && (
        <div className="account-add">
          <p className="small account-login">
            <Coded text={loginSaying(program.login, typed)} />
          </p>
          <Button
            disabled={loginWhy !== undefined}
            // default: `loginWhy` is the hint of a button: with none, the button says what it does.
            title={loginWhy ?? `Check the login signed in under ${typed} and add it`}
            onClick={addLogin}
          >
            Add login
          </Button>
        </div>
      )}
      {page.closed !== null && (
        <p className="failed small" role="alert">
          No account can be added or taken, and no agent runs: {page.closed}
        </p>
      )}
      {busy?.kind === 'add' && (
        <p className="muted small" role="status">
          Checking the token: this may take up to two minutes.
        </p>
      )}
      {busy?.kind === 'addLogin' && (
        <p className="muted small" role="status">
          Checking the login: this may take up to two minutes.
        </p>
      )}
      {said !== null && (
        <p className={said.ok ? 'said' : 'failed'} role={said.ok ? 'status' : 'alert'}>
          {said.words}
        </p>
      )}
    </>
  );
}

/// A move the engine made, one line: when, the account it left, the account it took, and why, the usage limit of the
/// account it left with when that resets where it was said, as a usage limit is said in the accounts' table.
function MoveRow({ move: m, now }: { move: AccountMove; now: number }) {
  const why = `reached its usage limit${m.leftResets === null ? '' : `, ${resetsWords(m.leftResets, now)}`}`;
  // default: a move with no account it left from is said in words, `no account`.
  const from = m.from ?? 'no account';
  return (
    <tr>
      <td title={fullTime(m.at)}>{clock(m.at)}</td>
      <td title={from}>
        <span className="mono">{from}</span>
      </td>
      <td title={m.to}>
        <span className="mono">{m.to}</span>
      </td>
      <td title={`${from} ${why}`}>{why}</td>
    </tr>
  );
}

/// An account's row: its name, with when it was added and until when its token lasts on pointing, and in the look of a
/// warning from a month before the token ends, that it does, of a token that ends; of an account of a login, that it is
/// one and what it costs on pointing, and, where its latest look failed because the program could not run under it, the
/// command that signs it in again; its usage;
/// and what may be done to it.
function AccountRow({ account: a, page, now, asking, busy, onUse, onAsk, onRemove }: {
  account: AccountsPage['accounts'][number];
  page: AccountsPage;
  now: number;
  asking: boolean;
  busy: boolean;
  onUse: () => void;
  onAsk: (yes: boolean) => void;
  onRemove: () => void;
}) {
  const left = a.lasts === null ? null : a.lasts - now;
  const ending = left !== null && left <= ENDING;
  // Signing in again is what mends a login that the program could not run under; a failed look of another kind (the
  // network down, the service busy) mends itself, and is said by the usage's own word.
  const facts = page.programs.find((p) => p.name === a.program);
  // default: an account of a program no longer offered has no facts, and nothing says its program reports no usage, so
  // its cell says the usage was not seen.
  const reported = facts?.usageReported ?? true;
  const signIn = a.login && facts !== undefined && facts.login !== null && a.usage.cannotRun ? facts.login : null;
  const ofOther = a.program !== page.inUseProgram;
  // The program is said where more than one may have accounts, so that a row of the engine's own program is not marked
  // in a page with no other; and on a row of another program than the engine runs, which has no Use, whichever are
  // offered.
  const marked = page.programs.length > 1 || ofOther;
  const busyWhy = busy ? 'An act on an account is on its way' : undefined;
  const cache = `${a.name}'s cache`;
  const use = `Run the agents under ${a.name} from now on: each line's next round writes its session to ${cache}`;
  return (
    <tr>
      <td
        title={
          (marked ? `${SETTINGS_ACCOUNT_WORDS.rowProgram(a.program)} ` : '') +
          (a.login
            ? `Added ${fullTime(a.added)}. ${LOGIN_WORDS}`
            : a.lasts === null
              ? `Added ${fullTime(a.added)}.`
              : `Added ${fullTime(a.added)}; its token lasts until ${fullTime(a.lasts)}.`)
        }
      >
        <span className="mono">{a.name}</span>
        {marked && (
          <span
            className="muted"
            title={
              ofOther
                ? SETTINGS_ACCOUNT_WORDS.ofAnotherProgram(a.program, page.inUseProgram)
                : SETTINGS_ACCOUNT_WORDS.rowProgram(a.program)
            }
          >
            {' '}
            · {a.program}
          </span>
        )}
        {a.login && <span className="muted"> · login</span>}
        {ending && left !== null && (
          <span className="warn-text">{left > 0 ? ` · its token ends in ${duration(left)}` : ' · its token ended'}</span>
        )}
        {signIn !== null && (
          <div className="small">
            Sign it in again: <Coded text={`\`${signIn.replaceAll('{name}', a.name)}\``} />
          </div>
        )}
      </td>
      <UsageCell usage={a.usage} limit={a.limit} now={now} reported={reported} />
      <td>
        {page.inUse === a.name ? (
          <span className="tag account-in-use">in use</span>
        ) : asking ? (
          <span className="ask-line">
            Remove {a.name} and {a.login ? 'its sign-in' : 'its token'}?{' '}
            <Button
              disabled={busy}
              title={
                // default: `busyWhy` is the hint of a button: with none, the button says what it does.
                busyWhy ??
                (a.login
                  ? `Remove ${a.name} and delete its login directory, which keeps the sign-in; its sessions stay`
                  : `Remove ${a.name} and delete its token from the keychain`)
              }
              onClick={onRemove}
            >
              Remove it
            </Button>{' '}
            <Button onClick={() => onAsk(false)}>Cancel</Button>
          </span>
        ) : (
          <>
            {/* An account of another program than the engine runs is taken by no one: the program mark says why. */}
            {!ofOther && (
              // default: `busyWhy` and `closed` are the hint of a button: with none, the button says what it does.
              <Button disabled={busy || page.closed !== null} title={busyWhy ?? page.closed ?? use} onClick={onUse}>
                Use
              </Button>
            )}{' '}
            {/* default: `busyWhy` is the hint of a button: with none, the button says what it does. */}
            <Button disabled={busy} title={busyWhy ?? `Remove ${a.name}`} onClick={() => onAsk(true)}>
              Remove
            </Button>
          </>
        )}
      </td>
    </tr>
  );
}

/// An account's usage cell, on one line as every cell of the table is: the usage limit the engine holds the account's
/// rounds at, as its records say, until its reset has passed, since it is what holds the rounds, or else the limit the
/// service said it met naming no window; each window the service last named under it, by the name the service gives
/// it, with how much of it is used and how long until it resets and when, joined; then "looking" while a look under it is under way, or
/// "not seen" where nothing was heard of it, or "no usage reported" where the program never says any; and "failed"
/// where its latest look failed. A limit, and a window the
/// service lets through only with a warning or not at all, are in the look of a warning, and a failed look in the look
/// of a failure. On pointing, the cell says the whole line, when the service said it, what the warning's colour means,
/// and why the look failed.
function UsageCell({ usage, limit, now, reported }: {
  usage: AccountUsage;
  limit: AccountsPage['accounts'][number]['limit'];
  now: number;
  reported: boolean;
}) {
  const held = limit !== null && (limit.resets === null || limit.resets > now) ? limit : null;
  const atLimit =
    held !== null
      ? held.resets === null
        ? `at its limit since ${clock(held.since)}`
        : `at its limit · ${resetsWords(held.resets, now)}`
      : usage.atLimit !== null
        ? usage.atLimit.resets === null
          ? 'at its limit'
          : `at its limit · ${resetsWords(usage.atLimit.resets, now)}`
        : null;
  const parts: { text: string; look?: string }[] = [];
  if (atLimit !== null) parts.push({ text: atLimit, look: 'warn-text' });
  for (const w of usage.windows) {
    const used = w.utilization === null ? '' : ` ${Math.round(w.utilization * 100)}%`;
    const resets = w.resets === null ? '' : ` · ${resetsWords(w.resets, now)}`;
    parts.push({ text: `${w.name}${used}${resets}`, look: w.allowed ? undefined : 'warn-text' });
  }
  if (usage.looking) parts.push({ text: 'looking', look: 'muted' });
  else if (parts.length === 0 && usage.failed === null) {
    parts.push({ text: reported ? 'not seen' : 'no usage reported', look: 'muted' });
  }
  if (usage.failed !== null) parts.push({ text: 'failed', look: 'failed' });
  const title = [
    parts.map((p) => p.text).join(' · '),
    usage.seen === null ? null : `Said by the service ${fullTime(usage.seen)}.`,
    parts.some((p) => p.look === 'warn-text')
      ? 'In the look of a warning: the account at its limit, or a window the service lets its calls through in only ' +
        'with a warning or not at all.'
      : null,
    usage.failed === null ? null : `The latest look under it failed: ${usage.failed}`,
  ]
    .filter((line) => line !== null)
    .join('\n');
  return (
    <td title={title}>
      {parts.map((p, i) => (
        <span key={i}>
          {i > 0 && ' · '}
          <span className={p.look}>{p.text}</span>
        </span>
      ))}
    </td>
  );
}

/// The colours of the meanings the accent keeps clear of, as the page names them.
const MEANING_WORDS: Record<Meaning, string> = {
  red: 'the red of a problem',
  orange: "the orange of a block's meaning changed",
  yellow: 'the yellow of a call under way',
  green: 'the green of a work done',
};

/// Why a colour is not taken as the accent, in a clause, the colour as a value.
function refusedWords(colour: string, why: Refusal): ReactNode {
  return (
    <>
      <span className="mono">{colour}</span>
      {why === 'grey'
        ? ' is too grey to stand apart from the muted words and a pause'
        : ` is too near ${MEANING_WORDS[why]}, which keeps its meaning`}
    </>
  );
}

/// The accent the page is drawn in: the presets as a switch, each with a mark of the accent it gives in light and in
/// dark, and a colour of the owner's own beside them, taken as the browser's picker closes; one that is refused leaves
/// the accent as it was, and the part says why under them, once, until the next colour is picked.
function AccentPart() {
  const accent = useAccent();
  const [refused, setRefused] = useState<{ colour: string; why: Refusal } | null>(null);
  const box = useRef<HTMLInputElement>(null);
  // default: no accent picked is the default accent, by definition.
  const inForce = accent.colour ?? DEFAULT_ACCENT;
  const own = accent.colour !== null && !PRESETS.some((p) => p.colour === accent.colour);
  const marks = useMemo(() => PRESETS.map((p) => tones(p.colour)), []);
  const pick = useCallback((colour: string) => {
    const why = pickAccent(colour);
    setRefused(why === null ? null : { colour, why });
    // A colour refused does not stay in the box: it shows the accent in force.
    // default: no accent in force is the default accent, by definition.
    if (why !== null && box.current !== null) box.current.value = accentNow() ?? DEFAULT_ACCENT;
  }, []);
  // On the browser's `change`, which a colour picker sends as it closes, and not on each step of a drag in it, which
  // would draw the whole page and say why anew at every step.
  useEffect(() => {
    const input = box.current;
    if (input === null) return;
    const changed = () => pick(input.value);
    input.addEventListener('change', changed);
    return () => input.removeEventListener('change', changed);
  }, [pick]);
  useEffect(() => {
    if (box.current !== null) box.current.value = inForce;
  }, [inForce]);
  return (
    <PanelPart label="Accent, kept in this browser">
      <div className="accent-pick">
        <Switch
          label="The accent, kept in this browser"
          value={own ? '' : inForce}
          onChange={pick}
          choices={PRESETS.map((p, i) => ({
            value: p.colour,
            name: (
              <>
                <span
                  className="accent-mark"
                  style={
                    {
                      '--accent-mark': marks[i].light.accent,
                      '--accent-mark-dark': marks[i].dark.accent,
                    } as CSSProperties
                  }
                />
                {p.name}
              </>
            ),
            title:
              p.colour === DEFAULT_ACCENT
                ? 'Draw the page in its own blue, kept in this browser'
                : `Draw the page's accent in ${p.name.toLowerCase()}, kept in this browser`,
          }))}
        />
        <label
          className={own ? 'accent-own accent-own-taken' : 'accent-own'}
          title="Draw the page's accent in a colour of your own, kept in this browser: the page takes its hue and strength, and draws each tone as light as it reads on its ground"
        >
          Your own
          <input ref={box} type="color" className="accent-box" defaultValue={inForce} />
        </label>
      </div>
      {refused !== null ? (
        <p className="failed small" role="alert">
          {refusedWords(refused.colour, refused.why)}: the accent stays as it was, and takes a colour from blue to
          purple.
        </p>
      ) : (
        accent.refused !== null && (
          <p className="failed small" role="alert">
            The colour kept in this browser is refused now: {refusedWords(accent.refused.colour, accent.refused.why)}.
            The page is drawn in its own blue until another is picked.
          </p>
        )
      )}
    </PanelPart>
  );
}
