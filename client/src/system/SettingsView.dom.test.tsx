// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { fixtureSettings, fixtureSettingsOf, fixtureSettingsOfAccounts, type SettingsSlice } from './fixtures';
import {
  box,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  known,
  labels,
  part,
  save,
  settingsSource,
  settle,
  stepperValue,
  stepTo,
  type,
} from './settings/harness';

afterEach(cleanUp);

// What the frame's tests look at: the keys they change (the slots of one project, the language, a title's length, the names
// passed on to agents, the money a work is let on with, and how long a session is kept warm), the bar and the file's facts.
// The test of the page's sections draws the whole page.
const CUT: SettingsSlice = {
  sections: [],
  keys: [
    'owner.',
    'projects.wf-agents.slots',
    'items.title_max',
    'agents.env',
    'agents.let_on_allowance_usd',
    'agents.programs.claude.warm_minutes',
  ],
  projects: ['wf-agents'],
  programs: true,
};
pageOfThisFile(CUT);

describe('the Settings view', () => {
  // The sections' order and the keys each draws are of the whole page, which this test draws.
  it('stands in five sections, in order, each with its own keys, the accounts saying that they take effect at once', async () => {
    const page = draw(settingsSource(undefined, 'whole').source);
    await settle();
    expect(labels(page)).toEqual([
      'Accounts take effect at once; their ceilings are saved with the page',
      'Levels',
      'Running',
      'Projects',
      'Others',
    ]);
    const boxes = (label: string) =>
      [...part(page, label).querySelectorAll('input, select, [role="group"]')].map((b) => b.getAttribute('aria-label'));
    expect(boxes('Levels')).toContain('Items up to 3');
    expect(boxes('Levels')).toContain('Rounds up to 3');
    expect(boxes('Levels')).toContain('agents.programs.claude.models.1');
    expect(boxes('Running')).toEqual([
      'projects.wf-agents.slots',
      'projects.site.slots',
      'projects.notes.slots',
      'projects.drafts.slots',
      'agents.work_budget_usd',
      'agents.let_on_allowance_usd',
    ]);
    expect(boxes('Projects')).toContain('projects.wf-agents.repo');
    expect(boxes('Projects')).not.toContain('projects.wf-agents.slots');
    expect(part(page, 'Others').querySelector('[data-key="owner.language"]')).not.toBeNull();
    expect(part(page, 'Accounts take effect at once; their ceilings are saved with the page').querySelector('table[aria-label="The accounts"]')).not.toBeNull();
  });

  // The facts under the title are of the file alone: the page of the accounts is page enough.
  it('writes the settings file’s path, and that git keeps it committed', async () => {
    const page = draw(settingsSource(fixtureSettingsOfAccounts()).source);
    await settle();
    expect(page.querySelector('.view-facts')?.textContent).toBe('/data/install.toml');
    expect(page.querySelector('.view-line')?.textContent).toContain('committed in git');
    expect(page.querySelector('.view-line')?.textContent).not.toContain('not committed');
  });

  it('says that changes in the settings file are not committed where git says so', async () => {
    const uncommitted = draw(settingsSource({ ...fixtureSettingsOfAccounts(), git: { committed: false } }).source);
    await settle();
    expect(uncommitted.querySelector('.view-line')?.textContent).toContain('changes not committed in git');
  });

  it('says nothing of git where the settings file is outside it', async () => {
    const outside = draw(settingsSource({ ...fixtureSettingsOfAccounts(), git: null }).source);
    await settle();
    expect(outside.querySelector('.view-line')?.textContent).not.toContain('git');
  });

  it('has no bar at the foot while nothing is changed', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(dock(page)).toBeNull();
    expect(save(page)).toBeUndefined();
  });

  it('saves only what changed, a count as a number, and says what was done', async () => {
    const s = settingsSource();
    // A draft this browser kept holds a slots that is no number, which no stepper gives: it is said, and held back.
    localStorage.setItem('settings-draft', JSON.stringify({ 'projects.wf-agents.slots': 'four' }));
    const page = draw(s.source);
    await settle();
    expect(save(page).disabled).toBe(true);
    expect(page.querySelector('ul.failed')?.textContent).toBe('projects.wf-agents.slots is a whole number');
    stepTo(page, 'projects.wf-agents.slots', 4);
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'projects.wf-agents.slots', value: 4 }] }]);
    expect(page.querySelector('.said')?.textContent).toBe(
      'Saved: projects.wf-agents.slots = 4 instead of 3, and committed. The engine runs with it now.',
    );
    expect(dock(page)).toBeNull();
    expect(s.reads).toBe(2);
  });

  it('sends a list of names as a list and dollars as a number, and says the engine takes them as it starts again', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const tags = box(page, 'agents.env');
    act(() => (tags.querySelector('button.link') as HTMLButtonElement).click());
    type(box(page, 'agents.env: the name to add'), 'RUSTUP_HOME');
    act(() => ([...tags.querySelectorAll('button')].find((b) => b.textContent === 'Add') as HTMLButtonElement).click());
    type(box(page, 'agents.let_on_allowance_usd'), '7.5');
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([
      {
        base: 'fixture',
        set: [
          { key: 'agents.env', value: ['HTTPS_PROXY', 'RUSTUP_HOME'] },
          { key: 'agents.let_on_allowance_usd', value: 7.5 },
        ],
      },
    ]);
    expect(page.querySelector('.said')?.textContent).toContain('The engine takes it as it starts again.');
  });

  it('says only the slots are run now where it saved other keys too', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 4);
    type(box(page, 'agents.let_on_allowance_usd'), '8');
    act(() => save(page).click());
    await settle();
    expect(page.querySelector('.said')?.textContent).toContain(
      'The engine runs with the slots now, and takes the rest as it starts again.',
    );
  });

  it('checks only the keys changed, and leaves to the engine what only it refuses', async () => {
    const page0 = fixtureSettings();
    const own = page0.projects.find((p) => p.name === 'wf-agents')!.tables[0];
    own.keys = own.keys.map((k) => (k.key === 'slots' ? { ...k, written: '0' } : k));
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    expect(save(page).disabled).toBe(false);
    expect(page.querySelector('ul.failed')).toBeNull();
  });

  it('says that the file could not be read again after a refusal, with why, and that what is shown is from before', async () => {
    const s = settingsSource();
    s.refuse = 'install.toml changed since the page read it: read it again, and change it then';
    const page = draw(s.source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 5);
    s.source.loadSettings = async () => {
      throw new Error('the engine is not running');
    };
    act(() => save(page).click());
    await settle();
    expect(page.querySelector('.read-failed')?.textContent).toBe(
      'The settings could not be read again: the engine is not running. What is shown is from before.',
    );
  });

  it('keeps what was typed through a refusal and the file changed under it', async () => {
    const s = settingsSource();
    s.refuse = 'install.toml changed since the page read it: read it again, and change it then';
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    stepTo(page, 'projects.wf-agents.slots', 5);
    // Someone changed the file: the save is refused, the file read anew, and what was typed stays on it.
    const changed = fixtureSettingsOf(CUT);
    changed.base = 'changed';
    const items = changed.tables.find((t) => t.name === 'items')!;
    items.keys = items.keys.map((k) => (k.key === 'title_max' ? { ...k, written: '30' } : k));
    s.page = changed;
    act(() => save(page).click());
    await settle();
    // The refusal is said in the bar, in the engine's words, and the bar stays with what is not saved.
    expect([...dock(page)!.querySelectorAll('[role="alert"]')].map((a) => a.textContent)).toEqual([`Refused: ${s.refuse}`]);
    expect(box(page, 'owner.language').value).toBe('English');
    expect(stepperValue(page, 'projects.wf-agents.slots')).toBe('5');
    s.refuse = null;
    act(() => save(page).click());
    await settle();
    expect(s.sent.at(-1)).toEqual({
      base: 'changed',
      set: [
        { key: 'owner.language', value: 'English' },
        { key: 'projects.wf-agents.slots', value: 5 },
      ],
    });
  });

  // The page drawn anew, as on a reload: what was typed comes back, but a key whose value the file now has is no longer a change.
  it('keeps what was typed through a reload, and drops a key the file now has', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'Japanese');
    stepTo(page, 'projects.wf-agents.slots', 6);
    const later = fixtureSettingsOf(CUT);
    later.base = 'later';
    const own = later.projects.find((p) => p.name === 'wf-agents')!.tables[0];
    own.keys = own.keys.map((k) => (k.key === 'slots' ? { ...k, written: '6' } : k));
    s.page = later;
    const again = draw(s.source);
    await settle();
    expect(box(again, 'owner.language').value).toBe('Japanese');
    expect(stepperValue(again, 'projects.wf-agents.slots')).toBe('6');
    expect(JSON.parse(localStorage.getItem('settings-draft') ?? '{}')).toEqual({ 'owner.language': 'Japanese' });
  });

  it('saves nothing onto changes not committed, and says the file does not read', async () => {
    const s = settingsSource({ ...fixtureSettings(), git: { committed: false }, unreadable: 'items.unknown: no such key' });
    const page = draw(s.source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 4);
    const why = 'install.toml has changes not committed';
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toContain(why);
    // The bar says it where it stands, over the button, and Save and restart is held back the same.
    expect(dock(page)!.textContent).toContain(why);
    type(box(page, 'owner.language'), 'English');
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
    expect(page.querySelector('.read-failed')).toBeNull();
    expect(page.querySelector('.view-fault')?.textContent).toBe('The file does not read as settings: items.unknown: no such key');
  });

  // A change is worked out from what the owner typed against the file, not collected from the sections: a key that no
  // section labels (a draft kept from before, for a key the page draws no box for now) is still a change, and is saved.
  it('lists and saves a key changed that no section names, by its key', async () => {
    const page0 = fixtureSettings();
    // Claude keeps no cache here, so the page draws no row for how long to keep a session warm.
    page0.programs = [known('claude')];
    localStorage.setItem('settings-draft', JSON.stringify({ 'agents.programs.claude.warm_minutes': '30' }));
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    expect(box(page, 'agents.programs.claude.warm_minutes')).toBeNull();
    expect(dock(page)!.querySelector('.dock-says')?.textContent).toBe('1 change not saved · 1 takes effect only after a restart');
    act(() => (dockButton(page, 'Show changes') as HTMLButtonElement).click());
    expect([...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent))).toEqual([
      ['agents.programs.claude.warm_minutes', '55 → 30', 'after a restart', 'Undo'],
    ]);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'agents.programs.claude.warm_minutes', value: 30 }] }]);
  });
});
