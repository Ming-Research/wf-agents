import { describe, expect, it } from 'vitest';

import { SETTINGS_PROJECT_WORDS } from '../../works/words';
import { fixtureAccounts, fixtureSettings } from '../fixtures';
import {
  addedKey,
  addedPendings,
  addedProblems,
  addedProjects,
  addedSets,
  ceilingChanges,
  ceilingKey,
  ceilingWindows,
  changeables,
  type Draft,
  lacks,
  machinesOf,
  namesOf,
  slotsLeast,
  stillChanged,
  tickedRunners,
  withAdded,
  withoutAdded,
  withoutAnyAdded,
} from './model';

const keys = () => changeables(fixtureSettings());
const runnersOf = (project: string) => keys().find((c) => c.key === `projects.${project}.github.runners`)!;

it('keeps a saved or drafted ceiling for the extra weekly reading editable under its own name', () => {
  const page = fixtureAccounts();
  const home = page.accounts[1];
  const window = 'seven_day_overage_included';
  home.usage.windows.push({ ...home.usage.windows[0], name: window, lapses: false });
  const key = ceilingKey(home, window);
  const draft = { [key]: '82' };
  expect(ceilingWindows(home, {})).toEqual(['seven_day']);
  expect(ceilingWindows(home, draft)).toEqual(['seven_day', window]);
  home.ceilings = [{ window, percent: 75 }];
  expect(ceilingWindows(home, {})).toEqual(['seven_day', window]);
  expect(ceilingChanges(draft, page)).toEqual([{ key, account: home.name, window, saved: '75', typed: '82' }]);
});

describe('a list of names typed or written in a file', () => {
  // A file's list written over lines may end with the comma TOML allows. Fails where it reads as no list, which made a file
  // that is right a value the page refused.
  it('reads a list whose last name is followed by a comma, as TOML allows', () => {
    expect(namesOf('["github",\n  "14900k",\n]')).toEqual(['github', '14900k']);
    expect(namesOf('["github", "14900k"]')).toEqual(['github', '14900k']);
    expect(namesOf('[]')).toEqual([]);
  });

  it('still refuses a list that is no list of names', () => {
    expect(namesOf('["a",,]')).toBeNull();
    expect(namesOf('[1]')).toBeNull();
    expect(namesOf('["a\\nb"]')).toBeNull();
    expect(namesOf('[')).toBeNull();
  });
});

describe('the machines the projects’ checks run on', () => {
  it('are github and then each machine the projects’ lists name, in the order they first stand', () => {
    expect(machinesOf(keys())).toEqual(['github', '14900k', 'nuc']);
  });

  // The columns are the file's, so that they do not come and go while a box is ticked. Fails where the draft is read.
  it('are read from the file’s lists and not from what was ticked since', () => {
    const all = keys().map((c) => (c.key === 'projects.notes.github.runners' ? { ...c, value: '["github","laptop"]' } : c));
    expect(machinesOf(all)).toEqual(['github', '14900k', 'nuc', 'laptop']);
    expect(machinesOf([])).toEqual(['github']);
  });

  it('are changed in a project’s list by a tick, keeping the file’s order, and a list put back is the file’s own text', () => {
    const own = runnersOf('wf-agents');
    const columns = ['github', '14900k', 'nuc'];
    expect(tickedRunners(own, own.value, 'nuc', true, columns)).toBe('["github","14900k","nuc"]');
    expect(tickedRunners(own, own.value, 'github', false, columns)).toBe('["14900k"]');
    // Ticked again, the machine goes back to its place in the file's list, and the list is the file's.
    expect(tickedRunners(own, '["14900k"]', 'github', true, columns)).toBe(own.value);
    // A machine the file does not list goes after those it does, in the order of the columns.
    const site = runnersOf('site');
    expect(tickedRunners(site, site.value, '14900k', true, columns)).toBe('["github","nuc","14900k"]');
  });
});

describe('the projects added on the page', () => {
  const draft = () => withAdded(withAdded({}, ['github', 'nuc']), ['github']);

  it('stand in the draft by the number they were added under, with every field given', () => {
    expect(addedProjects(draft())).toEqual([
      { id: 1, name: '', repo: '', main: 'main', repository: '', slots: '1', runners: ['github', 'nuc'] },
      { id: 2, name: '', repo: '', main: 'main', repository: '', slots: '1', runners: ['github'] },
    ]);
    expect(Object.keys(draft()).sort()).toContain(addedKey(2, 'runners'));
  });

  it('are kept by the page against the file, which has none of them, and are taken out one by one or all together', () => {
    const typed: Draft = { ...draft(), 'owner.language': 'Chinese' };
    expect(Object.keys(stillChanged(typed, keys()))).toEqual(expect.arrayContaining([addedKey(1, 'name'), addedKey(2, 'name')]));
    expect(Object.keys(stillChanged(typed, keys()))).not.toContain('owner.language');
    expect(addedProjects(withoutAdded(typed, 1)).map((a) => a.id)).toEqual([2]);
    expect(withoutAnyAdded(typed)).toEqual({ 'owner.language': 'Chinese' });
    // The next number is after the highest, so that one taken out does not give its number to another at once.
    expect(addedProjects(withAdded(withoutAdded(typed, 1), [])).map((a) => a.id)).toEqual([2, 3]);
  });

  it('lack what is not given, and say it in the words of the catalogue, as the bar does', () => {
    const [one] = addedProjects(withAdded({}, ['github']));
    expect(lacks(one)).toEqual(['a name', 'a checkout', 'a GitHub repository']);
    expect(lacks({ ...one, name: ' ', repo: '/a' })).toEqual(['a name', 'a GitHub repository']);
    expect(lacks({ ...one, name: 'docs', repo: '/a', repository: 'o/r' })).toEqual([]);
    const [pending] = addedPendings([one]);
    expect(pending).toMatchObject({ key: 'new.1', label: 'New project · new project', from: null });
    expect(pending.missing).toBe('New project · new project needs a name, a checkout and a GitHub repository');
    expect(addedPendings([{ ...one, name: 'docs', repo: '/a', repository: 'o/r' }])[0].missing).toBeUndefined();
    expect(SETTINGS_PROJECT_WORDS.needs(['a name', 'a checkout'])).toBe('needs a name and a checkout');
  });

  it('are written with the five keys of a project, the name quoted where a bare key may not hold it', () => {
    const [docs, odd] = addedProjects({
      ...withAdded(withAdded({}, ['github', 'nuc']), ['github']),
      ...Object.fromEntries([
        [addedKey(1, 'name'), ' docs '],
        [addedKey(1, 'repo'), '/path/to/docs'],
        [addedKey(1, 'repository'), 'owner/docs'],
        [addedKey(2, 'name'), 'a.b'],
        [addedKey(2, 'repo'), '/x'],
        [addedKey(2, 'repository'), 'o/r'],
        [addedKey(2, 'slots'), '3'],
      ]),
    });
    expect(addedSets([docs, odd])).toEqual([
      { key: 'projects.docs.repo', value: '/path/to/docs' },
      { key: 'projects.docs.main', value: 'main' },
      { key: 'projects.docs.slots', value: 1 },
      { key: 'projects.docs.github.repository', value: 'owner/docs' },
      { key: 'projects.docs.github.runners', value: ['github', 'nuc'] },
      { key: 'projects."a.b".repo', value: '/x' },
      { key: 'projects."a.b".main', value: 'main' },
      { key: 'projects."a.b".slots', value: 3 },
      { key: 'projects."a.b".github.repository', value: 'o/r' },
      { key: 'projects."a.b".github.runners', value: ['github'] },
    ]);
  });

  it('are refused for a name the file or another new project has, a text on two lines, a repository that is not owner/name, and slots below the engine’s least', () => {
    const [one, two] = addedProjects(withAdded(withAdded({}, []), []));
    const given = { repo: '/a', repository: 'o/r' };
    expect(addedProblems([{ ...one, ...given, name: 'docs' }], ['site'], 1)).toEqual([]);
    expect(addedProblems([{ ...one, ...given, name: 'site' }], ['site'], 1)).toEqual(['site is already a project']);
    expect(addedProblems([{ ...one, ...given, name: 'docs' }, { ...two, ...given, name: 'docs' }], [], 1)).toEqual([
      'docs is already a project',
    ]);
    expect(addedProblems([{ ...one, ...given, name: 'a\nb' }], [], 1)).toEqual(['The name of a new project is one line']);
    expect(addedProblems([{ ...one, ...given, name: 'x', repository: 'nope' }], [], 1)).toEqual([
      'nope is no GitHub repository: it is owner/name',
    ]);
    expect(addedProblems([{ ...one, ...given, name: 'x', slots: '0' }], [], 1)).toEqual([
      'The slots of a new project are a whole number, 1 at least: 0',
    ]);
    // A file that names no project gives no least: any whole number is taken, as the engine says when it reads the file.
    expect(addedProblems([{ ...one, ...given, name: 'x', slots: '0' }], [], undefined)).toEqual([]);
    expect(addedProblems([{ ...one, ...given, name: 'x', main: ' ' }], [], 1)).toEqual(['The main branch of a new project is a name']);
  });

  it('take the least of slots from the engine’s key of the file’s projects, and none where the engine or the file names none', () => {
    const least = keys().map((c) => (c.key.endsWith('.slots') ? { ...c, least: 2 } : c));
    expect(slotsLeast(least)).toBe(2);
    expect(slotsLeast(keys())).toBeUndefined();
    expect(slotsLeast([])).toBeUndefined();
  });
});
