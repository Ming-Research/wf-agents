// @vitest-environment happy-dom
import '../../dom-setup';

import { afterEach, describe, expect, it } from 'vitest';

import keysRs from '../../../../crates/carry_base/src/settings/keys.rs?raw';
import type { SettingsKey, SettingsPage } from '../api';
import { fixtureSettings } from '../fixtures';
import { cleanUp, draw, known, pageOfThisFile, settingsSource, settle } from './harness';
import { levelsLabels } from './LevelsSection';
import { changeables, type Changeable, type Label, machinesOf } from './model';
import { othersLabels } from './OthersSection';
import { projectsLabels } from './ProjectsSection';
import { runningLabels } from './RunningSection';

afterEach(cleanUp);

// The one test that draws draws the whole page: it is warmed with the whole page.
pageOfThisFile('whole');

/// The paths of the keys of the engine's table as it writes them (`_` stands for any name), and those of them it names as the
/// file's alone, which the page has no box for.
const TABLE = keysRs.slice(keysRs.indexOf('pub fn keys()'));
const KEY = /(?:required|by_default|key)\(\s*"([a-z_.]+)"/;
const ALONE = [...TABLE.matchAll(new RegExp(`file_only\\(\\s*${KEY.source}`, 'g'))].map((m) => m[1]);
/// The paths of the keys the engine lets the page change.
const PATTERNS = [...TABLE.matchAll(new RegExp(KEY.source, 'g'))].map((m) => m[1]).filter((p) => !ALONE.includes(p));

const matches = (pattern: string, key: string) =>
  new RegExp(`^${pattern.split('.').map((p) => (p === '_' ? '[^.]+' : p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))).join('\\.')}$`).test(key);

/// The page with a second program that keeps a cache and reports no cost, whose tables hold every key of a program's, and
/// a project whose direct checks run on a machine of their own.
function completePage(): SettingsPage {
  const page = fixtureSettings();
  const count = { kind: 'count' } as const;
  const name = { kind: 'name' } as const;
  const key = (k: string, written: string, change: SettingsKey['change']): SettingsKey => ({
    key: k,
    written,
    running: null,
    change,
  });
  page.programs.push(known('codex', { priced: true, cacheMinutes: 30 }));
  page.tables.push(
    { name: 'agents.programs.codex', leftOut: false, keys: [key('command', '"codex"', name), key('warm_minutes', '25', count)] },
    {
      name: 'agents.programs.codex.models',
      leftOut: false,
      keys: ['1', '2', '3'].map((l) => key(l, '"gpt-x"', name)),
    },
    {
      name: 'agents.programs.codex.efforts',
      leftOut: false,
      keys: ['1', '2', '3'].map((l) => key(l, '"medium"', { kind: 'effort' })),
    },
    {
      name: 'agents.programs.codex.compact_at',
      leftOut: false,
      keys: ['1', '2', '3'].map((l) => key(l, '200000', count)),
    },
    {
      name: 'agents.programs.codex.prices.gpt-x',
      leftOut: false,
      keys: ['input', 'cached', 'output'].map((p) => key(p, '1.0', { kind: 'price' })),
    },
  );
  page.projects[0].tables.push({
    name: `projects.${page.projects[0].name}.github.direct`,
    leftOut: false,
    keys: [key('ssh', '"builder"', null), key('slots', '2', null), key('reach_slots', '2', null)],
  });
  return page;
}

/// The sections that name a key, by the lists of keys each gives the page's list of what is not saved.
function owners(lists: Record<string, Label[]>, key: string): string[] {
  return Object.entries(lists)
    .filter(([, labels]) => labels.some((l) => l.key === key))
    .map(([section]) => section);
}

const listsOf = (page: SettingsPage, keys: Changeable[]) => ({
  levels: levelsLabels(page, keys, (c) => c.value),
  running: runningLabels(keys),
  projects: projectsLabels(keys),
  others: othersLabels(page, keys),
});

describe("the keys of the engine's table and the sections of the Settings view", () => {
  it('reads the engine’s table of keys as many as it has, so that what is compared below is not an empty list', () => {
    expect(PATTERNS.length).toBeGreaterThan(35);
    expect(PATTERNS).toContain('agents.programs._.prices._.output');
    expect(PATTERNS).toContain('projects._.slots');
    expect(PATTERNS).toContain('github_app.app_id');
  });

  it('leaves the keys the table names as the file’s alone to the file: the page lists them as written and no box changes them', () => {
    expect(ALONE).toEqual([
      'projects._.allowed_config',
      'projects._.github.direct.ssh',
      'projects._.github.direct.slots',
      'projects._.github.direct.reach_slots',
      'projects._.github.remote',
      'projects._.github.start_minutes',
      'projects._.github.gh',
      'install.signing_identity',
    ]);
    const page = completePage();
    const tables = [...page.tables, ...page.projects.flatMap((p) => p.tables)];
    const listed = tables.flatMap((t) => t.keys.map((k) => `${t.name}.${k.key}`));
    const keys = changeables(page).map((c) => c.key);
    for (const alone of ALONE) {
      const at = listed.filter((k) => matches(alone, k));
      expect(at.length, `${alone} is listed in the file's tables`).toBeGreaterThan(0);
      expect(keys.filter((k) => matches(alone, k)), `${alone} is changed by a box`).toEqual([]);
    }
  });

  it('has a key in the page for each key of the engine’s table and none that the table does not have', () => {
    const keys = changeables(completePage()).map((c) => c.key);
    expect(PATTERNS.filter((p) => !keys.some((k) => matches(p, k)))).toEqual([]);
    expect(keys.filter((k) => !PATTERNS.some((p) => matches(p, k)))).toEqual([]);
  });

  it('puts each key in one section, none in none and none in two', () => {
    const page = completePage();
    const keys = changeables(page);
    const lists = listsOf(page, keys);
    expect(keys.filter((c) => owners(lists, c.key).length !== 1).map((c) => [c.key, owners(lists, c.key)])).toEqual([]);
    for (const [section, labels] of Object.entries(lists)) {
      expect(new Set(labels.map((l) => l.key)).size, `${section} lists a key twice`).toBe(labels.length);
    }
  });

  it('finds a key left out of every section, and one listed in two', () => {
    const page = completePage();
    const keys = changeables(page);
    const lists = listsOf(page, keys);
    expect(owners({ ...lists, others: lists.others.filter((l) => l.key !== 'backup.keep') }, 'backup.keep')).toEqual([]);
    expect(owners({ ...lists, levels: [...lists.levels, { key: 'backup.keep', label: 'again' }] }, 'backup.keep')).toEqual([
      'levels',
      'others',
    ]);
  });

  // The page drawn is the whole page, with a second program: every key of every section has its control, and the one control.
  it('draws a control for each key the page changes, once, in the section that names it', async () => {
    const page0 = completePage();
    const page = draw(settingsSource(page0, 'whole').source);
    await settle();
    const columns = machinesOf(changeables(page0)).length;
    // How many controls each name has: a control is named by its key, or is one of the boxes that hold the key between them
    // (a list of machines is a box to tick for each machine of the table, so it has as many boxes as the table has columns).
    // One pass over the page counts them all; an element named both ways counts once for each name.
    const controls = new Map<string, number>();
    for (const e of page.querySelectorAll('[aria-label], input[data-key]')) {
      const names = new Set([e.getAttribute('aria-label'), e.matches('input[data-key]') ? e.getAttribute('data-key') : null]);
      for (const name of names) if (name !== null) controls.set(name, (controls.get(name) ?? 0) + 1);
    }
    // The highest level of items and of rounds is a radio for each level, each named by the column and the level; every
    // other key is one control named by its key.
    const radios: Record<string, string> = { 'items.highest_level': 'Items up to', 'agents.highest_level': 'Rounds up to' };
    for (const c of changeables(page0)) {
      const names = c.key in radios ? page0.levels.map((l) => `${radios[c.key]} ${l}`) : [c.key];
      for (const name of names) {
        const drawn = controls.get(name) ?? 0;
        expect(drawn, `no control for ${c.key}: ${name}`).toBeGreaterThan(0);
        expect(drawn, `${name} drawn once`).toBe(c.key.endsWith('.github.runners') ? columns : 1);
      }
    }
  });
});
