// The Others section of the Settings view: what is set once for the installation and belongs to none of the other sections,
// in groups, each a column of rows, a label and its control, drawn by what the key is: a count a stepper, a few levels a
// choice, a name a box, a list of names tags. The rows are declared once, and what they declare gives both what is drawn
// and the names the list of what is not saved gives the keys.

import { type CSSProperties, useMemo } from 'react';

import { DEFAULT_ACCENT, pickAccent, PRESETS, tones, useAccent } from '../../accent';
import { Switch } from '../../parts';
import type { ProgramFacts, SettingsPage } from '../api';
import { Choices, DefaultTag, Field, NameTags, SelectBox, Stepper, TextBox, Unit } from './controls';
import { type Changeable, type Label, problem, type Range, rangeOf, type SectionProps } from './model';

/// How a key is drawn.
type Control =
  | { kind: 'levels' }
  | { kind: 'count'; step: number; least: number; most: number; unit: string; mostFrom?: string }
  | { kind: 'pick'; options: string[] }
  | { kind: 'text'; short?: boolean }
  | { kind: 'names' };

interface Row {
  key: string;
  label: string;
  control: Control;
}

interface Group {
  name: string;
  rows: Row[];
}

/// The languages the agents write to the owner in; the file may name another, which stays as it is.
const LANGUAGES = ['Chinese', 'English', 'Japanese'];

/// The ranges of the counts that the engine gives no range of: the page's own choice of what a sensible number is. What the
/// engine does limit (its least, the key a count may not pass, the cache a session is kept warm within) comes from the
/// engine's table and is laid over these.
const OWN = {
  title: { least: 5, most: 60 },
  children: { least: 1, most: 100 },
  subagents: { least: 0, most: 10 },
  wait: { least: 0, most: 600 },
  keep: { least: 0, most: 60 },
  warm: { least: 0 },
};
/// The step of the counts of minutes.
const MINUTES = 5;

/// The largest step of minutes below the minutes a program keeps a session in its cache; none where the program keeps none.
function warmest(p: ProgramFacts): number | null {
  if (p.cacheMinutes === null) return null;
  return Math.max(0, Math.floor((p.cacheMinutes - 1) / MINUTES) * MINUTES);
}

/// The groups of rows, each only of the keys the page has, in the order the page draws them.
export function othersGroups(page: SettingsPage, keys: Changeable[]): Group[] {
  const has = (key: string) => keys.some((c) => c.key === key);
  const rows = (list: Row[]) => list.filter((r) => has(r.key));
  const warm = page.programs.flatMap((p): Row[] => {
    const most = warmest(p);
    if (most === null) return [];
    const several = page.programs.filter((q) => q.cacheMinutes !== null).length > 1;
    return [
      {
        key: `agents.programs.${p.name}.warm_minutes`,
        label: several ? `Keep a ${p.name} session warm` : 'Keep a session warm',
        control: {
          kind: 'count',
          step: MINUTES,
          least: OWN.warm.least,
          most,
          unit: 'minutes',
          mostFrom: `${p.name} keeps a session ${p.cacheMinutes} minutes in its cache`,
        },
      },
    ];
  });
  const commands = page.programs.map(
    (p): Row => ({
      key: `agents.programs.${p.name}.command`,
      label: page.programs.length > 1 ? `Command that runs ${p.name}` : 'Command that runs the agents',
      control: { kind: 'text' },
    }),
  );
  const count = (key: string, label: string, unit: string, own: { least: number; most: number }, step = 1): Row => ({
    key,
    label,
    control: { kind: 'count', step, unit, ...own },
  });
  const groups: Group[] = [
    {
      name: 'Items',
      rows: rows([
        { key: 'items.default_level', label: 'A new item starts at', control: { kind: 'levels' } },
        { key: 'items.root_level', label: 'A project’s root item is at', control: { kind: 'levels' } },
        count('items.title_max', 'A title has at most', 'words', OWN.title),
        count('items.children_warn', 'Warn past', 'open children', OWN.children),
        count('items.children_max', 'Refuse past', 'open children', OWN.children),
      ]),
    },
    {
      name: 'Agents',
      rows: [
        ...rows([
          { key: 'owner.language', label: 'Agents write to the owner in', control: { kind: 'pick', options: LANGUAGES } },
          count('agents.subagents.most', 'A round may start', 'subagents', OWN.subagents),
        ]),
        ...rows(warm),
        ...rows(commands),
        ...rows([{ key: 'agents.env', label: 'Passed on to agents', control: { kind: 'names' } }]),
      ],
    },
    {
      name: 'Waits',
      rows: rows([
        count('wait.machine_minutes', 'For a machine', 'minutes', OWN.wait, MINUTES),
        count('wait.queued_minutes', "In GitHub's queue", 'minutes', OWN.wait, MINUTES),
        count('wait.turn_minutes', "For the project's turn", 'minutes', OWN.wait, MINUTES),
      ]),
    },
    {
      name: 'Backup',
      rows: rows([
        { key: 'backup.repository', label: 'Copies go to', control: { kind: 'text' } },
        count('backup.keep', 'Copies kept', 'copies', OWN.keep),
        { key: 'backup.gh', label: 'Copies are pushed with', control: { kind: 'text' } },
      ]),
    },
    {
      name: 'GitHub App',
      rows: rows([
        { key: 'github_app.app_id', label: 'App ID', control: { kind: 'text', short: true } },
        { key: 'github_app.installation_id', label: 'Installation ID', control: { kind: 'text', short: true } },
        { key: 'github_app.private_key', label: 'Private key', control: { kind: 'text' } },
      ]),
    },
    {
      name: 'Commits and the engine',
      rows: rows([
        { key: 'commits.name', label: 'Commits are by', control: { kind: 'text' } },
        { key: 'commits.email', label: 'Commit email', control: { kind: 'text' } },
        {
          key: 'engine.project',
          label: "The engine's observations go to",
          control: { kind: 'pick', options: page.projects.map((p) => p.name) },
        },
      ]),
    },
    {
      name: 'Machines',
      rows: rows([{ key: 'machines.engine_only', label: 'Kept for the engine alone', control: { kind: 'names' } }]),
    },
  ];
  return groups.filter((g) => g.rows.length > 0);
}

/// The keys of the section, each with the words the list of what is not saved names it by, in the order the section draws them.
export function othersLabels(page: SettingsPage, keys: Changeable[]): Label[] {
  return othersGroups(page, keys).flatMap((g) => g.rows.map((r) => ({ key: r.key, label: r.label })));
}

export function OthersSection({ page, keys, valueOf, set, named }: SectionProps) {
  const groups = useMemo(() => othersGroups(page, keys), [page, keys]);
  const byKey = new Map(keys.map((c) => [c.key, c]));
  return (
    <div className="others">
      {groups.map((g) => (
        <section key={g.name} className="settings-group" aria-label={g.name}>
          <h4 className="settings-group-name">{g.name}</h4>
          {g.rows.map((r) => {
            const c = byKey.get(r.key);
            if (c === undefined) return null;
            const value = valueOf(c);
            // A value as the file has it is no fault of what was typed.
            const wrong = value === c.value ? null : problem(c, value, named);
            return (
              <Field key={r.key} c={c} value={value} label={r.label} problem={wrong}>
                <RowControl row={r} c={c} value={value} keys={keys} valueOf={valueOf} set={set} page={page} />
              </Field>
            );
          })}
        </section>
      ))}
      <Look />
    </div>
  );
}

function RowControl({ row, c, value, keys, valueOf, set, page }: {
  row: Row;
  c: Changeable;
  value: string;
  keys: Changeable[];
  valueOf: (c: Changeable) => string;
  set: (key: string, value: string) => void;
  page: SettingsPage;
}) {
  const onChange = (v: string) => set(c.key, v);
  const control = row.control;
  switch (control.kind) {
    case 'levels': {
      const top = c.atMost === undefined ? undefined : keys.find((k) => k.key === c.atMost);
      const highest = top === undefined ? '' : valueOf(top);
      const limit = page.levels.indexOf(highest);
      return (
        <>
          <Choices
            c={c}
            value={value}
            options={page.levels.map((level, i) => ({
              value: level,
              ...(limit >= 0 && i > limit ? { off: `No higher than ${highest}: the highest level an item may be at (${c.atMost})` } : {}),
            }))}
            onChange={onChange}
          />
          <DefaultTag c={c} value={value} />
        </>
      );
    }
    case 'count': {
      const range: Range = { ...rangeOf(c, keys, valueOf, { min: control.least, max: control.most }) };
      if (control.mostFrom !== undefined && range.max === control.most) range.maxFrom = control.mostFrom;
      return (
        <>
          <Stepper c={c} value={value} step={control.step} range={range} onChange={onChange} />
          <Unit>{control.unit}</Unit>
          <DefaultTag c={c} value={value} />
        </>
      );
    }
    case 'pick':
      return (
        <>
          <SelectBox c={c} value={value} options={control.options} onChange={onChange} />
          <DefaultTag c={c} value={value} />
        </>
      );
    case 'text':
      return (
        <>
          <TextBox c={c} value={value} short={control.short} onChange={onChange} />
          <DefaultTag c={c} value={value} />
        </>
      );
    case 'names':
      return (
        <>
          <NameTags c={c} value={value} onChange={onChange} />
          <DefaultTag c={c} value={value} />
        </>
      );
  }
}

/// The accent the page is drawn in, which is no setting of the file: four colours to choose from, each a mark of the
/// accent it gives in the theme in force, named on pointing at it and for a reader that does not see the colour, kept in
/// this browser and taken as it is picked, with no word of the draft or the bar of what is not saved.
export function Look() {
  const accent = useAccent();
  // default: no accent picked is the default accent, by definition.
  const inForce = accent.colour ?? DEFAULT_ACCENT;
  const marks = useMemo(() => PRESETS.map((p) => tones(p.colour)), []);
  return (
    <section className="settings-group" aria-label="Look">
      <h4 className="settings-group-name">Look</h4>
      <div className="settings-field">
        <div className="settings-field-label">Accent</div>
        <div className="settings-field-control accent-choices">
          <Switch
            label="The accent, kept in this browser"
            value={inForce}
            onChange={(colour) => pickAccent(colour)}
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
                  <span className="visually-hidden">{p.name}</span>
                </>
              ),
              title:
                p.colour === DEFAULT_ACCENT
                  ? 'Draw the page in its own blue, kept in this browser'
                  : `Draw the page's accent in ${p.name.toLowerCase()}, kept in this browser`,
            }))}
          />
        </div>
      </div>
      <p className="muted small">Kept in this browser; takes effect at once.</p>
    </section>
  );
}
