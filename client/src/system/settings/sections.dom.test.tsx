// @vitest-environment happy-dom
import '../../dom-setup';

import { afterEach, describe, expect, it } from 'vitest';

import keysRs from '../../../../crates/carry_base/src/settings/keys.rs?raw';
import type { SettingsKey, SettingsPage } from '../api';
import { fixtureSettings } from '../fixtures';
import { box, cleanUp, draw, known, settingsSource, settle } from './harness';
import { levelsLabels } from './LevelsSection';
import { changeables, type Changeable, type Label } from './model';
import { othersLabels } from './OthersSection';
import { projectsLabels } from './ProjectsSection';
import { runningLabels } from './RunningSection';

afterEach(cleanUp);

/// The paths of the keys the engine lets the page change, as its table of keys writes them (`_` stands for any name).
const PATTERNS = [...keysRs.slice(keysRs.indexOf('pub fn keys()')).matchAll(/(?:required|by_default|key)\(\s*"([a-z_.]+)"/g)].map(
  (m) => m[1],
);

const matches = (pattern: string, key: string) =>
  new RegExp(`^${pattern.split('.').map((p) => (p === '_' ? '[^.]+' : p.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))).join('\\.')}$`).test(key);

/// The page with a second program that keeps a cache and reports no cost, whose tables hold every key of a program's.
function completePage(): SettingsPage {
  const page = fixtureSettings();
  const count = { kind: 'count' } as const;
  const name = { kind: 'name' } as const;
  const key = (k: string, written: string, change: SettingsKey['change']): SettingsKey => ({
    key: k,
    written,
    running: null,
    change,
    takes: 'atStart',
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

  it('draws a control for each key the page changes, once, in the section that names it', async () => {
    const page0 = completePage();
    const page = draw(settingsSource(page0).source);
    await settle();
    // The highest level of items and of rounds is a radio for each level, each named by the column and the level; every
    // other key is one control named by its key.
    const radios: Record<string, string> = { 'items.highest_level': 'Items up to', 'agents.highest_level': 'Rounds up to' };
    for (const c of changeables(page0)) {
      const names = c.key in radios ? page0.levels.map((l) => `${radios[c.key]} ${l}`) : [c.key];
      for (const name of names) {
        expect(box(page, name), `no control for ${c.key}: ${name}`).not.toBeNull();
        expect(page.querySelectorAll(`[aria-label="${name}"]`).length, `${name} drawn once`).toBe(1);
      }
    }
  });
});
