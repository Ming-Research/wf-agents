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
  lineButton,
  restartChoice,
  save,
  settingsSource,
  settle,
  stepperValue,
  stepTo,
  type,
  viewLine,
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
const buttons = (root: ParentNode) => [...(dock(root)?.querySelectorAll('button') ?? [])].map((b) => b.textContent);
const told = (root: ParentNode) => root.querySelector('[role="status"]');

describe('the bar at the foot of the Settings view', () => {
  it('says how many changes are not saved, in the singular and the plural, and nothing of a restart', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect(dock(page)).toBeNull();
    stepTo(page, 'projects.wf-agents.slots', 4);
    expect(says(page)).toBe('1 change not saved');
    type(box(page, 'owner.language'), 'English');
    expect(says(page)).toBe('2 changes not saved');
    act(() => more(page, 'items.title_max').click());
    expect(says(page)).toBe('3 changes not saved');
    // Every save puts what it saves in force at once, so the bar has no button that restarts, and no word of a restart.
    expect(buttons(page)).toEqual(['Show changes', 'Undo all', 'Save']);
    expect(dock(page)!.textContent).not.toMatch(/restart/i);
  });

  it('lists the changes on Show changes, each with its name, what it was and is to be and an Undo, in the order of the page', async () => {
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
      ['wf-agents slots', '3 → 4', 'Undo'],
      ['A title has at most', '20 → 21', 'Undo'],
      ['Agents write to the owner in', 'Chinese → English', 'Undo'],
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
    expect(says(page)).toBe('1 change not saved');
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

  // The engine puts what a save wrote in force at once, whichever key it is: the answer says so for a language as for a
  // count of slots. Fails where the answer still says that the engine takes the key as it starts again, or says nothing.
  it('says of a save of any key that the engine runs with it now', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'owner.language', value: 'English' }] }]);
    expect(told(page)?.textContent).toBe(
      'Saved: projects.wf-agents.slots = 4 instead of 3, and committed. The engine runs with it now.',
    );
    expect(told(page)?.querySelector('.failed')).toBeNull();
  });

  // Where the engine could not take what was written, the file stands as written and the page says why, in red, in place of
  // saying it is in force; the change is no longer one not saved. Fails where the page says the engine runs with it, or
  // keeps the change among those not saved, or does not say why.
  it('says that a save was written and is not in force, and why, as a failure, and the change is no longer waiting', async () => {
    const s = settingsSource();
    s.notInForce = 'the carriers cannot take them';
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    act(() => save(page).click());
    await settle();
    expect(dock(page)).toBeNull();
    expect(told(page)?.querySelector('.said')?.textContent).toBe(
      'Saved: projects.wf-agents.slots = 4 instead of 3, and committed. ',
    );
    expect(told(page)?.querySelector('.failed')?.textContent).toBe(
      'The engine could not put it in force: the carriers cannot take them. The file stands as written; restart the engine to run with it.',
    );
    expect(told(page)?.textContent).not.toContain('The engine runs with it now');
  });

  // While a save is on its way Save is held back, with the one reason said on pointing and no word of it in the bar's
  // warning, and a press sends no second request. Fails where it can be pressed during it, a press sends again, or the
  // bar warns in orange of a save that is only on its way.
  it('holds Save back while a save is on its way, says nothing of it as a warning, and sends nothing twice', async () => {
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
    expect(dockButton(page, 'Save').disabled).toBe(true);
    expect(dockButton(page, 'Save').title).toBe('Saving');
    expect(dock(page)!.querySelector('.warn-text')).toBeNull();
    act(() => save(page).click());
    expect(calls).toBe(1);
    // The save came back refused: the button is given back, and the change is still there.
    release();
    await settle();
    expect(dockButton(page, 'Save').disabled).toBe(false);
    expect(dock(page)!.textContent).toContain('Refused: the file changed under it');
  });

  it('says in red what is still to be given, and holds Save back, where a key is opened and has no value yet', async () => {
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
  });
});

// The Restart stands in the line at the top of the view, so that it can be pressed with nothing waiting to be saved, as
// after the file was changed by hand, and it restarts the engine on the file as it stands.
describe('the restart of the engine, in the line at the top of the Settings view', () => {
  it('can be pressed with nothing waiting to be saved, asks what stays open in place of its button, and restarts as the owner chose', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(dock(page)).toBeNull();
    expect(lineButton(page, 'Restart').disabled).toBe(false);
    expect(lineButton(page, 'Restart').title).toContain('reads the settings file as it stands');
    act(() => lineButton(page, 'Restart').click());
    expect(viewLine(page)!.textContent).toContain('After the restart:');
    expect(restartChoice(page, 'keep open what is open now').checked).toBe(true);
    expect(restartChoice(page, 'open nothing until the owner starts the engine').checked).toBe(false);
    // Cancel gives the button back, and nothing is sent.
    act(() => lineButton(page, 'Cancel').click());
    expect(viewLine(page)!.textContent).not.toContain('After the restart:');
    expect(s.restarted).toEqual([]);
    act(() => lineButton(page, 'Restart').click());
    act(() => restartChoice(page, 'open nothing until the owner starts the engine').click());
    act(() => lineButton(page, 'Restart').click());
    await settle();
    expect(s.restarted).toEqual(['Held']);
    expect(s.sent).toEqual([]);
    expect(told(page)?.textContent).toBe(
      'The engine was told to restart; nothing is open until the owner starts the engine.',
    );
  });

  // A restart is of the file as it stands, not of what is typed: it saves nothing and leaves the draft as it is. Fails
  // where a restart sends a save, or takes the changes not saved away.
  it('restarts on the file as it stands, saving nothing, and leaves the changes not saved where they are', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    act(() => lineButton(page, 'Restart').click());
    act(() => lineButton(page, 'Restart').click());
    await settle();
    expect(s.restarted).toEqual(['GoOn']);
    expect(s.sent).toEqual([]);
    expect(says(page)).toBe('1 change not saved');
    expect(box(page, 'owner.language').value).toBe('English');
  });

  it('says why the engine was not restarted where it refused, and takes no word of a save back', async () => {
    const s = settingsSource();
    s.refuseRestart = 'the engine is already stopping';
    const page = draw(s.source);
    await settle();
    act(() => lineButton(page, 'Restart').click());
    act(() => lineButton(page, 'Restart').click());
    await settle();
    expect(s.restarted).toEqual(['GoOn']);
    expect(told(page)?.querySelector('.failed')?.textContent).toBe(
      'The engine was not restarted: the engine is already stopping',
    );
    expect(lineButton(page, 'Restart').disabled).toBe(false);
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
