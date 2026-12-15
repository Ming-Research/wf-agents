// The Others section of the Settings view: what is set once for the installation and belongs to none of the other sections,
// in groups, each a column of rows, a label and its control, drawn by what the key is: a count a stepper, a few levels a
// choice, a name a box, a list of names tags. The rows are declared once, and what they declare gives both what is drawn
// and the names the list of what is not saved gives the keys.

import { type CSSProperties, useMemo } from 'react';

import { DEFAULT_ACCENT, pickAccent, PRESETS, tones, useAccent } from '../../accent';
import { Switch } from '../../parts';
import { type Theme, useTheme } from '../../theme';
import { SETTINGS_OTHERS_WORDS as words } from '../../works/words';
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
        label: several ? words.warmOf(p.name) : words.warm,
        control: {
          kind: 'count',
          step: MINUTES,
          least: OWN.warm.least,
          most,
          unit: words.units.minutes,
          mostFrom: words.warmFrom(p.name, p.cacheMinutes),
        },
      },
    ];
  });
  const commands = page.programs.map(
    (p): Row => ({
      key: `agents.programs.${p.name}.command`,
      label: page.programs.length > 1 ? words.commandOf(p.name) : words.command,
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
      name: words.groups.items,
      rows: rows([
        { key: 'items.default_level', label: words.labels.itemStart, control: { kind: 'levels' } },
        { key: 'items.root_level', label: words.labels.rootItem, control: { kind: 'levels' } },
        count('items.title_max', words.labels.titleMax, words.units.words, OWN.title),
        count('items.children_warn', words.labels.childrenWarn, words.units.openChildren, OWN.children),
        count('items.children_max', words.labels.childrenMax, words.units.openChildren, OWN.children),
      ]),
    },
    {
      name: words.groups.agents,
      rows: [
        ...rows([
          { key: 'owner.language', label: words.labels.language, control: { kind: 'pick', options: LANGUAGES } },
          count('agents.subagents.most', words.labels.subagents, words.units.subagents, OWN.subagents),
        ]),
        ...rows(warm),
        ...rows(commands),
        ...rows([{ key: 'agents.env', label: words.labels.env, control: { kind: 'names' } }]),
      ],
    },
    {
      name: words.groups.waits,
      rows: rows([
        count('wait.machine_minutes', words.labels.waitMachine, words.units.minutes, OWN.wait, MINUTES),
        count('wait.queued_minutes', words.labels.waitQueued, words.units.minutes, OWN.wait, MINUTES),
        count('wait.turn_minutes', words.labels.waitTurn, words.units.minutes, OWN.wait, MINUTES),
      ]),
    },
    {
      name: words.groups.backup,
      rows: rows([
        { key: 'backup.repository', label: words.labels.backupTo, control: { kind: 'text' } },
        count('backup.keep', words.labels.backupKeep, words.units.copies, OWN.keep),
        { key: 'backup.gh', label: words.labels.backupWith, control: { kind: 'text' } },
      ]),
    },
    {
      name: words.groups.githubApp,
      rows: rows([
        { key: 'github_app.app_id', label: words.labels.appId, control: { kind: 'text', short: true } },
        { key: 'github_app.installation_id', label: words.labels.installationId, control: { kind: 'text', short: true } },
        { key: 'github_app.private_key', label: words.labels.privateKey, control: { kind: 'text' } },
      ]),
    },
    {
      name: words.groups.commits,
      rows: rows([
        { key: 'commits.name', label: words.labels.commitName, control: { kind: 'text' } },
        { key: 'commits.email', label: words.labels.commitEmail, control: { kind: 'text' } },
        {
          key: 'engine.project',
          label: words.labels.engineProject,
          control: { kind: 'pick', options: page.projects.map((p) => p.name) },
        },
      ]),
    },
    {
      name: words.groups.machines,
      rows: rows([{ key: 'machines.engine_only', label: words.labels.engineOnly, control: { kind: 'names' } }]),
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
              ...(limit >= 0 && i > limit ? { off: words.noHigher(highest, c.atMost) } : {}),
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

/// Theme and accent apply as soon as the owner picks them. This browser keeps both outside the installation's draft.
export function Look() {
  const [theme, setTheme] = useTheme();
  const accent = useAccent();
  // default: no accent picked is the default accent, by definition.
  const inForce = accent.colour ?? DEFAULT_ACCENT;
  const marks = useMemo(() => PRESETS.map((p) => tones(p.colour)), []);
  return (
    <section className="settings-group" aria-label={words.look}>
      <h4 className="settings-group-name">{words.look}</h4>
      <div className="settings-field">
        <div className="settings-field-label">{words.theme}</div>
        <div className="settings-field-control">
          <Switch<Theme>
            label={words.theme}
            value={theme}
            onChange={setTheme}
            choices={[
              { value: 'auto', name: words.auto, title: words.autoTitle },
              { value: 'light', name: words.light, title: words.light },
              { value: 'dark', name: words.dark, title: words.dark },
            ]}
          />
        </div>
      </div>
      <div className="settings-field">
        <div className="settings-field-label">{words.accent}</div>
        <div className="settings-field-control accent-choices">
          <Switch
            label={words.accentLabel}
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
                  ? words.accentDefault
                  : words.accentOther(p.name),
            }))}
          />
        </div>
      </div>
      <p className="muted small">{words.lookNote}</p>
    </section>
  );
}
