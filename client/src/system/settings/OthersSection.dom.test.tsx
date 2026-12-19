// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { MINUS, PLUS } from '../../parts';
import type { SettingsPage } from '../api';
import { fixtureSettings, type SettingsSlice } from '../fixtures';
import { box, cleanUp, pageOfThisFile, dock, dockButton, draw, known, save, settingsSource, settle, type } from './harness';

afterEach(cleanUp);

// The tests of this section look at the groups of the Others section, the agents' programs it names a row for, and the bar.
// The highest level of items is a key of the Levels section that the rows of the levels a new item starts at are bound by.
const CUT: SettingsSlice = { sections: ['others'], keys: ['items.highest_level'], programs: true };
pageOfThisFile(CUT);

/// A cut of the page to these keys alone, for a test that looks at a few rows of the section and not at the section.
const only = (...keys: string[]): SettingsSlice => ({ sections: [], keys });

const el = (root: ParentNode, key: string) => box(root, key) as unknown as HTMLElement;
const group = (root: ParentNode, name: string) =>
  [...root.querySelectorAll<HTMLElement>('section.settings-group')].find((g) => g.getAttribute('aria-label') === name)!;
const row = (root: ParentNode, key: string) => root.querySelector<HTMLElement>(`[data-key="${key}"]`)!;
const number = (root: ParentNode, key: string) => el(root, key).querySelector('.stepper-value')?.textContent;
const end = (root: ParentNode, key: string, which: 'Less' | 'More') =>
  el(root, key).querySelector<HTMLButtonElement>(`[aria-label="${which}"]`)!;
const press = (button: HTMLButtonElement, times = 1) => {
  for (let i = 0; i < times; i += 1) act(() => button.click());
};
const text = (e: Element) => e.textContent;

/// A key of the page, with its value as the file writes it changed.
function writing(page: SettingsPage, table: string, key: string, written: string | null): SettingsPage {
  const t = page.tables.find((t) => t.name === table)!;
  t.keys = t.keys.map((k) => (k.key === key ? { ...k, written } : k));
  return page;
}

describe("the Settings view's Others section", () => {
  it('draws its groups in order, each with the rows the engine’s keys give it, by the words the owner reads them in', async () => {
    const page = draw(settingsSource().source);
    await settle();
    expect([...page.querySelectorAll('.settings-group-name')].map(text)).toEqual([
      'Items',
      'Agents',
      'Waits',
      'Backup',
      'GitHub App',
      'Commits and the engine',
      'Machines',
      'Look',
    ]);
    const rows = (name: string) => [...group(page, name).querySelectorAll('.settings-field-label')].map(text);
    expect(rows('Items')).toEqual([
      'A new item starts at',
      'A project’s root item is at',
      'A title has at most',
      'Warn past',
      'Refuse past',
    ]);
    expect(rows('Agents')).toEqual([
      'Agents write to the owner in',
      'A round may start',
      'Keep a session warm',
      'Command that runs the agents',
      'Passed on to agents',
    ]);
    // The command of the program, which the Levels section no longer holds, is a box here.
    expect(box(page, 'agents.programs.claude.command').value).toBe('claude');
    expect(rows('Waits')).toEqual(['For a machine', "In GitHub's queue", "For the project's turn"]);
    expect(rows('Backup')).toEqual(['Copies go to', 'Copies kept', 'Copies are pushed with']);
    expect(rows('GitHub App')).toEqual(['App ID', 'Installation ID', 'Private key']);
    expect(rows('Commits and the engine')).toEqual(['Commits are by', 'Commit email', "The engine's observations go to"]);
    expect(rows('Machines')).toEqual(['Kept for the engine alone']);
    // What the rows end with: the count's unit outside its stepper, and a unit only where a number counts something.
    const units = (name: string) => [...group(page, name).querySelectorAll('.unit')].map(text);
    expect(units('Items')).toEqual(['words', 'open children', 'open children']);
    expect(units('Waits')).toEqual(['minutes', 'minutes', 'minutes']);
  });

  it('draws a count as a number alone between a button that lessens it and one that increases it, its unit outside', async () => {
    const page = draw(settingsSource(undefined, only('items.title_max', 'wait.turn_minutes')).source);
    await settle();
    const stepper = el(page, 'items.title_max');
    expect(number(page, 'items.title_max')).toBe('20');
    // Nothing but the number is inside the box: the buttons hold drawn marks and no character, and the unit is beside it.
    expect(stepper.textContent).toBe('20');
    expect(stepper.querySelector('.unit')).toBeNull();
    expect(stepper.nextElementSibling?.textContent).toBe('words');
    const marks = (which: 'Less' | 'More') => end(page, 'items.title_max', which).querySelector('svg path')?.getAttribute('d');
    expect(marks('Less')).toBe(MINUS);
    expect(marks('More')).toBe(PLUS);
    expect(end(page, 'items.title_max', 'Less').textContent).toBe('');
    expect(end(page, 'items.title_max', 'More').textContent).toBe('');
    expect(number(page, 'wait.turn_minutes')).toBe('30');
    expect(el(page, 'wait.turn_minutes').nextElementSibling?.textContent).toBe('minutes');
  });

  it('moves a count by a press, by its step, and greys the end it has reached, saying why on pointing at it', async () => {
    const page0 = fixtureSettings();
    writing(page0, 'items', 'title_max', '60');
    const page = draw(settingsSource(page0, only('items.title_max', 'wait.turn_minutes')).source);
    await settle();
    expect(end(page, 'items.title_max', 'More').disabled).toBe(true);
    expect(end(page, 'items.title_max', 'More').title).toBe('No higher than 60');
    expect(end(page, 'items.title_max', 'Less').disabled).toBe(false);
    press(end(page, 'items.title_max', 'Less'));
    expect(number(page, 'items.title_max')).toBe('59');
    // A minute count moves by five.
    press(end(page, 'wait.turn_minutes', 'More'));
    expect(number(page, 'wait.turn_minutes')).toBe('35');
  });

  it('greys the end of a count at its least, saying why on pointing at it, and the other end has no reason to give', async () => {
    const low = draw(settingsSource(writing(fixtureSettings(), 'items', 'title_max', '5'), only('items.title_max')).source);
    await settle();
    expect(end(low, 'items.title_max', 'Less').disabled).toBe(true);
    expect(end(low, 'items.title_max', 'Less').title).toBe('No lower than 5');
    expect(end(low, 'items.title_max', 'More').title).toBe('');
  });

  it('shows a value the file holds beyond the page’s range as it is, and lets it go back within the range only', async () => {
    const page = draw(settingsSource(writing(fixtureSettings(), 'items', 'title_max', '100'), only('items.title_max')).source);
    await settle();
    expect(number(page, 'items.title_max')).toBe('100');
    expect(end(page, 'items.title_max', 'More').disabled).toBe(true);
    press(end(page, 'items.title_max', 'Less'));
    expect(number(page, 'items.title_max')).toBe('60');
  });

  it('bounds the warning by the refusal and the refusal by the warning, as the engine’s table says', async () => {
    const page = draw(settingsSource(undefined, only('items.children_warn', 'items.children_max')).source);
    await settle();
    expect(number(page, 'items.children_warn')).toBe('10');
    expect(number(page, 'items.children_max')).toBe('15');
    press(end(page, 'items.children_warn', 'More'), 5);
    expect(number(page, 'items.children_warn')).toBe('15');
    expect(end(page, 'items.children_warn', 'More').disabled).toBe(true);
    expect(end(page, 'items.children_warn', 'More').title).toBe('No higher than 15: items.children_max is 15');
    expect(end(page, 'items.children_max', 'Less').disabled).toBe(true);
    expect(end(page, 'items.children_max', 'Less').title).toBe('No lower than 15: items.children_warn is 15');
    press(end(page, 'items.children_max', 'More'));
    expect(end(page, 'items.children_max', 'Less').disabled).toBe(false);
  });

  it('does not offer a number of copies kept under the least the engine takes', async () => {
    const page = draw(settingsSource(writing(fixtureSettings(), 'backup', 'keep', '1'), only('backup.keep')).source);
    await settle();
    expect(number(page, 'backup.keep')).toBe('1');
    expect(end(page, 'backup.keep', 'Less').disabled).toBe(true);
    expect(end(page, 'backup.keep', 'Less').title).toBe('No lower than 1: the engine takes no fewer');
  });

  it('does not let a new item start above the highest level an item may be at, and says why on pointing at the level', async () => {
    const page = draw(settingsSource(undefined, only('items.')).source);
    await settle();
    const levels = () => [...el(page, 'items.default_level').querySelectorAll('button')];
    expect(levels().map(text)).toEqual(['1', '2', '3']);
    expect(levels().map((b) => b.disabled)).toEqual([false, false, false]);
    act(() => box(page, 'Items up to 2').click());
    expect(levels().map((b) => b.disabled)).toEqual([false, false, true]);
    expect(levels()[2].title).toBe('No higher than 2: the highest level an item may be at (items.highest_level)');
    press(levels()[0]);
    expect(levels().map((b) => b.getAttribute('aria-pressed'))).toEqual(['true', 'false', 'false']);
  });

  it('does not let a project’s root item be above the highest level an item may be at', async () => {
    const page = draw(settingsSource(undefined, only('items.')).source);
    await settle();
    const levels = () => [...el(page, 'items.root_level').querySelectorAll('button')];
    expect(levels().map(text)).toEqual(['1', '2', '3']);
    expect(levels().map((b) => b.getAttribute('aria-pressed'))).toEqual(['false', 'false', 'true']);
    act(() => box(page, 'Items up to 2').click());
    expect(levels().map((b) => b.disabled)).toEqual([false, false, true]);
    expect(levels()[2].title).toBe('No higher than 2: the highest level an item may be at (items.highest_level)');
  });

  const warm: SettingsSlice = { sections: [], keys: ['agents.programs.'], programs: true };

  it('keeps a session warm for fewer minutes than the program keeps it in its cache', async () => {
    const page = draw(settingsSource(undefined, warm).source);
    await settle();
    // Claude keeps a session 60 minutes in its cache: the most is the step below it.
    expect(number(page, 'agents.programs.claude.warm_minutes')).toBe('55');
    expect(end(page, 'agents.programs.claude.warm_minutes', 'More').disabled).toBe(true);
    expect(end(page, 'agents.programs.claude.warm_minutes', 'More').title).toBe(
      'No higher than 55: claude keeps a session 60 minutes in its cache',
    );
    press(end(page, 'agents.programs.claude.warm_minutes', 'Less'));
    expect(number(page, 'agents.programs.claude.warm_minutes')).toBe('50');
  });

  it('keeps a session warm for no more than the file writes where that is less than the cache allows', async () => {
    const short = fixtureSettings();
    short.programs[0].cacheMinutes = 7;
    writing(short, 'agents.programs.claude', 'warm_minutes', '5');
    const little = draw(settingsSource(short, warm).source);
    await settle();
    expect(end(little, 'agents.programs.claude.warm_minutes', 'More').disabled).toBe(true);
    expect(end(little, 'agents.programs.claude.warm_minutes', 'More').title).toContain('No higher than 5:');
  });

  it('draws no row for how long to keep a session warm for a program that keeps none in its cache', async () => {
    const none = fixtureSettings();
    none.programs[0].cacheMinutes = null;
    const without = draw(settingsSource(none, warm).source);
    await settle();
    expect(row(without, 'agents.programs.claude.warm_minutes')).toBeNull();
    expect(box(without, 'agents.programs.claude.warm_minutes')).toBeNull();
  });

  it('names the row of each program that keeps a cache by the program, where more than one does', async () => {
    const two = fixtureSettings();
    two.programs = [two.programs[0], known('codex', { cacheMinutes: 30 })];
    two.tables.push({
      name: 'agents.programs.codex',
      leftOut: false,
      keys: [{ key: 'warm_minutes', written: '25', running: null, change: { kind: 'count' }, takes: 'atStart' }],
    });
    const page = draw(settingsSource(two, { sections: [], keys: ['owner.', 'agents.'], programs: true }).source);
    await settle();
    expect([...group(page, 'Agents').querySelectorAll('.settings-field-label')].map(text)).toEqual([
      'Agents write to the owner in',
      'A round may start',
      'Keep a claude session warm',
      'Keep a codex session warm',
      'Command that runs claude',
      'Passed on to agents',
    ]);
    expect(end(page, 'agents.programs.codex.warm_minutes', 'More').disabled).toBe(true);
    expect(end(page, 'agents.programs.codex.warm_minutes', 'More').title).toContain('No higher than 25:');
  });

  it('says in red under an id that is not a whole number of at least one, and holds the save back', async () => {
    const page = draw(settingsSource(undefined, only('github_app.app_id')).source);
    await settle();
    const problem = () => row(page, 'github_app.app_id').querySelector('.settings-field-problem')?.textContent;
    expect(problem()).toBeUndefined();
    type(box(page, 'github_app.app_id'), '0');
    expect(problem()).toBe('github_app.app_id is a whole number, 1 at least');
    expect(save(page).disabled).toBe(true);
    type(box(page, 'github_app.app_id'), '1.5');
    expect(problem()).toBe('github_app.app_id is a whole number');
    type(box(page, 'github_app.app_id'), '7');
    expect(problem()).toBeUndefined();
    expect(save(page).disabled).toBe(false);
  });

  it('says that the engine runs with its own value of a key the file leaves out, until the key is changed', async () => {
    const page = draw(settingsSource(undefined, only('wait.', 'items.')).source);
    await settle();
    const tag = (key: string) => row(page, key).querySelector('.settings-tag')?.textContent;
    // Left out of the file: the tag; written in it, though the engine has a default too: none.
    expect(tag('wait.queued_minutes')).toBe('default');
    expect(tag('wait.turn_minutes')).toBeUndefined();
    expect(tag('items.title_max')).toBeUndefined();
    press(end(page, 'wait.queued_minutes', 'More'));
    expect(tag('wait.queued_minutes')).toBeUndefined();
    act(() => dockButton(page, 'Show changes').click());
    act(() => dock(page)!.querySelector<HTMLButtonElement>('tbody button')!.click());
    expect(tag('wait.queued_minutes')).toBe('default');
    // A key whose absence is a state of its own has no default to tell of.
    expect(row(page, 'items.default_level').querySelector('.settings-tag')).toBeNull();
  });

  it('marks what is not saved at the row and on the control, and says on pointing what the file holds', async () => {
    const page = draw(settingsSource(undefined, only('owner.', 'commits.', 'items.')).source);
    await settle();
    const select = el(page, 'owner.language');
    expect(select.title).toBe('owner.language');
    expect(select.classList.contains('unsaved')).toBe(false);
    expect(row(page, 'owner.language').classList.contains('unsaved-row')).toBe(false);
    type(box(page, 'owner.language'), 'English');
    expect(select.title).toBe('In the file: Chinese. owner.language');
    expect(select.classList.contains('unsaved')).toBe(true);
    expect(row(page, 'owner.language').classList.contains('unsaved-row')).toBe(true);
    // The row's first cell is the one that carries the mark.
    expect(row(page, 'owner.language').firstElementChild?.classList.contains('settings-field-label')).toBe(true);

    type(box(page, 'commits.name'), 'someone');
    expect(el(page, 'commits.name').title).toBe('In the file: wf-agents. commits.name');
    expect(el(page, 'commits.name').classList.contains('unsaved')).toBe(true);

    press(end(page, 'items.title_max', 'More'));
    expect(el(page, 'items.title_max').title).toBe('In the file: 20. items.title_max');
    expect(el(page, 'items.title_max').classList.contains('unsaved')).toBe(true);

    act(() => el(page, 'items.default_level').querySelectorAll('button')[0].click());
    expect(el(page, 'items.default_level').parentElement?.title).toBe('In the file: 2. items.default_level');
    expect(el(page, 'items.default_level').classList.contains('switch-unsaved')).toBe(true);
    // A key not changed has none of it.
    expect(el(page, 'commits.email').classList.contains('unsaved')).toBe(false);
  });

  it('keeps a language the file names that the list does not, as it is among the choices', async () => {
    const page0 = writing(fixtureSettings(), 'owner', 'language', '"French"');
    // The choices of the project the engine's observations go to are the file's projects, whose names are all the test needs.
    const page = draw(settingsSource(page0, { ...CUT, projects: ['wf-agents', 'site', 'notes', 'drafts'] }).source);
    await settle();
    const select = box(page, 'owner.language') as unknown as HTMLSelectElement;
    expect([...select.options].map(text)).toEqual(['French', 'Chinese', 'English', 'Japanese']);
    expect(select.value).toBe('French');
    expect(dock(page)).toBeNull();
    const project = box(page, 'engine.project') as unknown as HTMLSelectElement;
    expect([...project.options].map(text)).toEqual(['wf-agents', 'site', 'notes', 'drafts']);
  });
});

describe("the Settings view's lists of names", () => {
  const tags = (page: ParentNode, key: string) => el(page, key);
  const adding = (key: string) => `wf-agents.settings-add.${key}`;
  const pressAdd = (page: ParentNode, key: string) =>
    act(() => tags(page, key).querySelector<HTMLButtonElement>('button.link')!.click());

  it('draws each name as a tag with a drawn cross that takes it out, and saves the list that is left', async () => {
    const s = settingsSource(undefined, only('agents.env'));
    const page = draw(s.source);
    await settle();
    const out = tags(page, 'agents.env').querySelector<HTMLButtonElement>('[aria-label="Take HTTPS_PROXY out"]')!;
    expect(out.textContent).toBe('');
    expect(out.querySelector('svg path')?.getAttribute('d')).toBe('M7 7 L17 17 M17 7 L7 17');
    act(() => out.click());
    expect(tags(page, 'agents.env').textContent).toBe('Add');
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'agents.env', value: [] }] }]);
  });

  it('keeps what was typed in the box that adds a name and was not added, by its key, through a reload, and forgets it as it is added or cancelled', async () => {
    const s = settingsSource(undefined, only('machines.', 'items.title_max'));
    const page = draw(s.source);
    await settle();
    pressAdd(page, 'machines.engine_only');
    type(box(page, 'machines.engine_only: the name to add'), 'nuc');
    expect(localStorage.getItem(adding('machines.engine_only'))).toBe('nuc');
    // What is typed there is no change of the file, and is kept apart from what the draft keeps.
    expect(dock(page)).toBeNull();
    expect(localStorage.getItem('settings-draft')).toBeNull();
    const again = draw(s.source);
    await settle();
    const reopened = box(again, 'machines.engine_only: the name to add');
    expect(reopened.value).toBe('nuc');
    // Another list's box is its own.
    expect(box(again, 'agents.env: the name to add')).toBeNull();
    // A change typed elsewhere and taken back leaves it be.
    press(end(again, 'items.title_max', 'More'));
    act(() => dockButton(again, 'Undo all').click());
    expect(localStorage.getItem(adding('machines.engine_only'))).toBe('nuc');
    act(() =>
      [...tags(again, 'machines.engine_only').querySelectorAll('button')].find((b) => b.textContent === 'Cancel')!.click(),
    );
    expect(localStorage.getItem(adding(`machines.engine_only`))).toBeNull();
    expect(box(again, 'machines.engine_only: the name to add')).toBeNull();
    pressAdd(again, 'machines.engine_only');
    type(box(again, 'machines.engine_only: the name to add'), 'nuc');
    act(() =>
      [...tags(again, 'machines.engine_only').querySelectorAll('button')].find((b) => b.textContent === 'Add')!.click(),
    );
    expect(localStorage.getItem(adding('machines.engine_only'))).toBeNull();
    expect(JSON.parse(localStorage.getItem('settings-draft') ?? '{}')).toEqual({ 'machines.engine_only': '["nuc"]' });
  });
});
