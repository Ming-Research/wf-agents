// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { type SettingsSlice } from '../fixtures';
import { OTHER } from './ProgramLevels';
import {
  box,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  known,
  save,
  settingsSource,
  settle,
  stepperValue,
  stepTo,
  type,
} from './harness';

afterEach(cleanUp);

// The tests of the bar change the slots of one project and three keys of the Others section, and the Codex test adds the
// tables of a program to what it draws.
const CUT: SettingsSlice = {
  sections: ['running'],
  keys: ['owner.', 'items.title_max', 'github_app.app_id'],
  projects: ['wf-agents'],
};
pageOfThisFile(CUT);

const says = (root: ParentNode) => dock(root)?.querySelector('.dock-says')?.textContent;
const rows = (root: ParentNode) =>
  [...(dock(root)?.querySelectorAll('tbody tr') ?? [])].map((r) => [...r.children].map((c) => c.textContent));
const more = (page: ParentNode, key: string) => box(page, key).querySelector<HTMLButtonElement>('[aria-label="More"]')!;
const radio = (page: ParentNode, words: string) =>
  [...dock(page)!.querySelectorAll('label')].find((l) => l.textContent?.includes(words))!.querySelector('input')!;

describe('the bar at the foot of the Settings view', () => {
  it('says how many changes are not saved and how many take effect only after a restart, in the singular and the plural', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(dock(page)).toBeNull();
    // The slots a save gives the engine at once; the language it takes as it starts again.
    stepTo(page, 'projects.wf-agents.slots', 4);
    expect(says(page)).toBe('1 change not saved · all take effect when saved');
    type(box(page, 'owner.language'), 'English');
    expect(says(page)).toBe('2 changes not saved · 1 takes effect only after a restart');
    act(() => more(page, 'items.title_max').click());
    expect(says(page)).toBe('3 changes not saved · 2 take effect only after a restart');
  });

  it('lists the changes on Show changes, each with its name, what it was and is to be, when it takes effect and an Undo, in the order of the page', async () => {
    const page = draw(settingsSource().source);
    await settle();
    // Typed in the opposite order of the page: Others' language, then its title, then the slots of Running.
    type(box(page, 'owner.language'), 'English');
    act(() => more(page, 'items.title_max').click());
    stepTo(page, 'projects.wf-agents.slots', 4);
    expect(dockButton(page, 'Hide changes')).toBeUndefined();
    expect(rows(page)).toEqual([]);
    act(() => dockButton(page, 'Show changes').click());
    expect(rows(page)).toEqual([
      ['wf-agents slots', '3 → 4', 'when saved', 'Undo'],
      ['A title has at most', '20 → 21', 'after a restart', 'Undo'],
      ['Agents write to the owner in', 'Chinese → English', 'after a restart', 'Undo'],
    ]);
    act(() => dockButton(page, 'Hide changes').click());
    expect(rows(page)).toEqual([]);
    expect(dockButton(page, 'Show changes')).toBeDefined();
  });

  it('takes one change back with its Undo', async () => {
    const page = draw(settingsSource().source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    stepTo(page, 'projects.wf-agents.slots', 4);
    act(() => dockButton(page, 'Show changes').click());
    const undo = dock(page)!.querySelectorAll<HTMLButtonElement>('tbody button');
    act(() => undo[0].click());
    expect(stepperValue(page, 'projects.wf-agents.slots')).toBe('3');
    expect(box(page, 'owner.language').value).toBe('English');
    expect(says(page)).toBe('1 change not saved · 1 takes effect only after a restart');
  });

  it('takes all of the changes back with Undo all, and then the bar is gone', async () => {
    const page = draw(settingsSource().source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    stepTo(page, 'projects.wf-agents.slots', 5);
    act(() => dockButton(page, 'Undo all').click());
    expect(dock(page)).toBeNull();
    expect(box(page, 'owner.language').value).toBe('Chinese');
    expect(stepperValue(page, 'projects.wf-agents.slots')).toBe('3');
    expect(localStorage.getItem('settings-draft')).toBeNull();
  });

  it('holds Save and restart back while nothing changed waits for a restart, and says why', async () => {
    const page = draw(settingsSource().source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 4);
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
    expect(dockButton(page, 'Save and restart').title).toBe('Nothing changed waits for a restart');
    expect(save(page).disabled).toBe(false);
    type(box(page, 'owner.language'), 'English');
    expect(dockButton(page, 'Save and restart').disabled).toBe(false);
  });

  it('asks what stays open after the restart in place of its buttons, saves, and then restarts as the owner chose', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    // What had been saved when the engine was asked to restart.
    let savedBefore = -1;
    const restart = s.source.restart;
    s.source.restart = async (works) => {
      savedBefore = s.sent.length;
      await restart(works);
    };
    type(box(page, 'owner.language'), 'English');
    act(() => dockButton(page, 'Save and restart').click());
    expect(dock(page)!.textContent).toContain('After the restart:');
    expect(radio(page, 'keep open what is open now').checked).toBe(true);
    expect(radio(page, 'open nothing until the owner starts the engine').checked).toBe(false);
    expect(dockButton(page, 'Undo all')).toBeUndefined();
    expect(dockButton(page, 'Save')).toBeUndefined();
    // Cancel gives the buttons back, and nothing is sent.
    act(() => dockButton(page, 'Cancel').click());
    expect(dockButton(page, 'Undo all')).toBeDefined();
    expect(s.sent).toEqual([]);
    act(() => dockButton(page, 'Save and restart').click());
    act(() => radio(page, 'open nothing until the owner starts the engine').click());
    act(() => dockButton(page, 'Save and restart').click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'owner.language', value: 'English' }] }]);
    expect(s.restarted).toEqual(['Held']);
    expect(savedBefore).toBe(1);
    expect(page.querySelector('[role="status"]')?.textContent).toContain(
      'The engine was told to restart; nothing is open until the owner starts the engine.',
    );
  });

  // The question for the restart stands only while the restart can be asked for. Fails where it stays after the one change
  // that waits for a restart is taken back, or after a value is typed that the key may not have, and its Save and restart
  // can still be pressed.
  it('takes the question for the restart back where nothing waits for a restart any longer or a value is not one the key may have', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    stepTo(page, 'projects.wf-agents.slots', 4);
    type(box(page, 'owner.language'), 'English');
    act(() => dockButton(page, 'Save and restart').click());
    expect(dock(page)!.textContent).toContain('After the restart:');
    // The change that waits for a restart is taken back: the slots a save gives at once are all that is left.
    act(() => dockButton(page, 'Show changes').click());
    const undo = [...dock(page)!.querySelectorAll('tbody tr')].find((r) => r.textContent?.includes('English'))!;
    act(() => undo.querySelector('button')!.click());
    expect(dock(page)!.textContent).not.toContain('After the restart:');
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
    expect(dockButton(page, 'Save and restart').title).toBe('Nothing changed waits for a restart');
    // Asked again with a change that waits, a value the key may not have takes the question back too.
    type(box(page, 'owner.language'), 'English');
    act(() => dockButton(page, 'Save and restart').click());
    expect(dock(page)!.textContent).toContain('After the restart:');
    type(box(page, 'github_app.app_id'), '0');
    expect(dock(page)!.textContent).not.toContain('After the restart:');
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
    expect(s.sent).toEqual([]);
    expect(s.restarted).toEqual([]);
  });

  // While a save is on its way both saves are held back, with the one reason said on pointing and no word of it in the bar's
  // warning, and a press sends no second request. Fails where either button can be pressed during it, a press sends again,
  // or the bar warns in orange of a save that is only on its way.
  it('holds both saves back while a save is on its way, says nothing of it as a warning, and sends nothing twice', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const saveSettings = s.source.saveSettings;
    let calls = 0;
    let release: () => void = () => undefined;
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    s.source.saveSettings = async (change) => {
      calls += 1;
      await held;
      return saveSettings(change);
    };
    s.refuse = 'the file changed under it';
    type(box(page, 'owner.language'), 'English');
    act(() => save(page).click());
    for (const name of ['Save', 'Save and restart']) {
      expect(dockButton(page, name).disabled, name).toBe(true);
      expect(dockButton(page, name).title, name).toBe('Saving');
    }
    expect(dock(page)!.querySelector('.warn-text')).toBeNull();
    act(() => save(page).click());
    act(() => dockButton(page, 'Save and restart').click());
    expect(dock(page)!.textContent).not.toContain('After the restart:');
    expect(calls).toBe(1);
    // The save came back refused: the buttons are given back, and the change is still there.
    release();
    await settle();
    expect(dockButton(page, 'Save').disabled).toBe(false);
    expect(dockButton(page, 'Save and restart').disabled).toBe(false);
    expect(dock(page)!.textContent).toContain('Refused: the file changed under it');
  });

  it('restarts keeping open what is open, as it asks first, and does not restart on a save that was refused', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    s.refuse = 'install.toml changed since the page read it';
    act(() => dockButton(page, 'Save and restart').click());
    act(() => dockButton(page, 'Save and restart').click());
    await settle();
    expect(s.sent).toHaveLength(1);
    expect(s.restarted).toEqual([]);
    expect(dock(page)!.textContent).toContain('Refused: install.toml changed since the page read it');
    s.refuse = null;
    act(() => dockButton(page, 'Save and restart').click());
    act(() => dockButton(page, 'Save and restart').click());
    await settle();
    expect(s.restarted).toEqual(['GoOn']);
  });

  it('says that a save stands where the restart after it was refused', async () => {
    const s = settingsSource();
    s.refuseRestart = 'the engine is already stopping';
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    act(() => dockButton(page, 'Save and restart').click());
    act(() => dockButton(page, 'Save and restart').click());
    await settle();
    expect(s.sent).toHaveLength(1);
    expect(page.querySelector('.said')?.textContent).toContain('Saved:');
    expect(page.querySelector('[role="status"] .failed')?.textContent).toBe(
      'The engine was not restarted: the engine is already stopping. What was saved stands, and the engine takes it as it starts again.',
    );
  });

  it('says in red what is still to be given, and holds both saves back, where a key is opened and has no value yet', async () => {
    const page0 = settingsSourceWithCodex();
    // The tables of the program were added to the page the file's cut left: this test keeps them.
    const s = settingsSource(page0, { ...CUT, keys: [...CUT.keys!, 'agents.programs.'], programs: true });
    const page = draw(s.source);
    await settle();
    // A level given a model the file gives no prices of opens its three prices, to be written with it.
    type(box(page, 'agents.programs.codex.models.1'), OTHER);
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    // The bar names a key as the section that draws it does: the Levels section names a price by its model.
    const red = [...dock(page)!.querySelectorAll('.failed')].map((e) => e.textContent);
    expect(red).toEqual(['in', 'cached', 'out'].map((p) => `gpt-6.2-sol price, ${p}: still to be given`));
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toBe('Something is still to be given');
    expect(dockButton(page, 'Save and restart').disabled).toBe(true);
  });
});

/// The page with Codex, an agents' program that reports no cost, among the programs the engine knows, the file giving its
/// models and their prices.
function settingsSourceWithCodex() {
  const page0 = settingsSource().page;
  page0.programs = [known('claude'), known('codex', { priced: true })];
  page0.tables.push({
    name: 'agents.programs.codex.models',
    leftOut: false,
    keys: ['1', '2', '3'].map((level) => ({ key: level, written: '"gpt-6-luna"', running: null, change: { kind: 'name' } })),
  });
  // The file gives the prices of the model the levels have, so that a model it has none of is the change to be given them.
  const price = (written: string) => ({ written, running: null, change: { kind: 'price' as const } });
  page0.tables.push({
    name: 'agents.programs.codex.prices.gpt-6-luna',
    leftOut: false,
    keys: [
      { key: 'input', ...price('0.25') },
      { key: 'cached', ...price('0.025') },
      { key: 'output', ...price('2.0') },
    ],
  });
  return page0;
}
