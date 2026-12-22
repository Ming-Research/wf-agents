// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it } from 'vitest';

import { fixtureSettings, fixtureSettingsWithCodex, fixtureSettingsWithUnwrittenCodex, fixtureSystem } from '../fixtures';
import type { SettingsKey, SettingsPage, System } from '../api';
import {
  box,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  part,
  save,
  settingsSource,
  settle,
  type,
  withCodex,
} from './harness';

afterEach(cleanUp);

// The tests of this section look at the table of the levels and a table for each agents' program, and the bar.
// The levels a new item and a project's root item start at are keys of the Others section that the radios of the table bound.
pageOfThisFile({ sections: ['levels'], keys: ['agents.programs.', 'items.default_level', 'items.root_level'], programs: true });

const name = { kind: 'name' } as const;
const count = { kind: 'count' } as const;

/// The fixture's page with a fourth level, as the owner's installation has: items up to 3, rounds up to the top, which the file
/// leaves out.
function withFourLevels(page: SettingsPage = fixtureSettings()): SettingsPage {
  page.levels = ['1', '2', '3', '4'];
  const key = (k: string, written: string, change: SettingsKey['change']): SettingsKey => ({
    key: k,
    written,
    running: null,
    change,
  });
  page.tables.push({
    name: 'agents.levels.4',
    leftOut: false,
    keys: [key('desc', '"The hardest studies"', name), { ...key('new_session_at', '', count), written: null, default: { kind: 'unset' } }],
  });
  page.tables.find((t) => t.name === 'agents.programs.claude.models')?.keys.push(key('4', '"claude-fable-5-2"', name));
  page.tables.find((t) => t.name === 'agents.programs.claude.efforts')?.keys.push(key('4', '"xhigh"', { kind: 'effort' }));
  page.tables.find((t) => t.name === 'agents.programs.claude.compact_at')?.keys.push(key('4', '500000', count));
  return page;
}

/// The page with the file's highest level of rounds written.
function roundsUpTo(page: SettingsPage, level: string): SettingsPage {
  const agents = page.tables.find((t) => t.name === 'agents')!;
  const highest = agents.keys.find((k) => k.key === 'highest_level')!;
  highest.written = `"${level}"`;
  highest.default = undefined;
  return page;
}

const levels = (page: ParentNode) => part(page as HTMLElement, 'Levels');
const table = (page: ParentNode) => levels(page).querySelector('table[aria-label="The levels"]')!;
const rows = (page: ParentNode) => [...table(page).querySelectorAll('tbody tr')];
const cells = (row: Element) => [...row.querySelectorAll('td')];
const radio = (page: ParentNode, column: 'Items up to' | 'Rounds up to', level: string) =>
  box(page, `${column} ${level}`);
const take = (input: HTMLInputElement) => act(() => input.click());
/// The bar's list of what is not saved, opened; each line as it reads.
const listed = (page: ParentNode) => {
  act(() => dockButton(page, 'Show changes').click());
  return [...dock(page)!.querySelectorAll('.dock-list tr')].map((r) => r.textContent);
};
const heads = (page: ParentNode) => [...table(page).querySelectorAll('th')].map((h) => h.textContent);

/// A system read whose levels spent what the fixture of the test says.
function spending(byLevel: System['byLevel']) {
  const s = settingsSource(withFourLevels());
  s.source.loadSystem = async (weeks) => ({ ...fixtureSystem(weeks), byLevel });
  return s;
}

const took = (usd: number, rounds: number) => ({
  ...fixtureSystem([]).spent,
  usdMicros: usd * 1_000_000,
  rounds,
});

describe("the Settings view's Levels section: the table of the levels", () => {
  // The levels are a table with the heads the owner's page has: the heading of the column of the lines that run above their item
  // is made of the names the engine gives, as the files write them, in monospace. Fails where the section lists the file's keys, or
  // names the lines in words of its own.
  it('is a table of the levels, a row for each, with the heads of the columns and the names of the lines above their item in the head of one', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    expect(heads(page)).toEqual([
      'Level',
      'Items up to',
      'Rounds up to',
      'plan_reviewer, deep_researcher, study run at',
      'Last 7 days',
      'What it is for',
      'New session',
    ]);
    expect(table(page).querySelector('th .mono')?.textContent).toBe('plan_reviewer, deep_researcher, study');
    expect(rows(page).map((r) => cells(r)[0].textContent)).toEqual(['1', '2', '3', '4']);
    expect(box(page, 'agents.levels.2.desc').value).toBe('Work of ordinary difficulty');
    expect(box(page, 'agents.levels.2.desc').title).toBe('Work of ordinary difficulty');
  });

  // With no line that runs above its item given, the column is not drawn, with its head: nothing would stand in it.
  it('draws no column of the lines above their item where the engine gives none', async () => {
    const none = fixtureSettings();
    none.raisedLines = [];
    const without = draw(settingsSource(none).source);
    await settle();
    expect(heads(without)).toEqual(['Level', 'Items up to', 'Rounds up to', 'Last 7 days', 'What it is for', 'New session']);
  });

  it('names the lines the engine gives in the head of their column', async () => {
    const one = fixtureSettings();
    one.raisedLines = [{ line: 'study', above: 1 }];
    const page = draw(settingsSource(one).source);
    await settle();
    expect(heads(page)[3]).toBe('study run at');
  });

  // The engine's order is the page's: the rows follow the levels as they are given and the page sorts none.
  it('draws the levels in the order the engine gives them', async () => {
    const given = fixtureSettings();
    given.levels = ['3', '1', '2'];
    const page = draw(settingsSource(given).source);
    await settle();
    expect(rows(page).map((r) => cells(r)[0].textContent)).toEqual(['3', '1', '2']);
  });

  // Each column of radios has one taken, the levels the file writes. A highest level the file leaves out is the top level,
  // taken, with the tag that says the file leaves it out; one it writes has none.
  it('takes in each column the level the file writes, the top level with a tag where the file leaves it out', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    const taken = (column: 'Items up to' | 'Rounds up to') =>
      ['1', '2', '3', '4'].map((l) => radio(page, column, l).checked);
    expect(taken('Items up to')).toEqual([false, false, true, false]);
    expect(taken('Rounds up to')).toEqual([false, false, false, true]);
    const tags = (n: number) => rows(page).map((r) => cells(r)[n].querySelector('.settings-tag')?.textContent ?? null);
    expect(tags(1)).toEqual([null, null, null, null]);
    expect(tags(2)).toEqual([null, null, null, 'default']);
    expect(rows(page)[3].querySelector('.settings-tag')?.getAttribute('title')).toBe(
      'The file leaves this out: the engine runs with this value',
    );
  });

  it('takes the rounds’ highest level the file writes, and tags no column', async () => {
    const written = draw(settingsSource(roundsUpTo(withFourLevels(), '3')).source);
    await settle();
    expect(radio(written, 'Rounds up to', '3').checked).toBe(true);
    expect(rows(written).map((r) => [1, 2].map((n) => cells(r)[n].querySelector('.settings-tag')))).toEqual(
      rows(written).map(() => [null, null]),
    );
  });

  // The line of range is each column's own, from the first level to the one taken; the rows above it have none.
  it('marks each column with a line of range from the first level to the one taken', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    const ranges = (n: number) => rows(page).map((r) => /range-(\w+)/.exec(cells(r)[n].className)?.[1] ?? null);
    expect(ranges(1)).toEqual(['first', 'mid', 'last', null]);
    expect(ranges(2)).toEqual(['first', 'mid', 'mid', 'last']);
    take(radio(page, 'Rounds up to', '3'));
    expect(ranges(2)).toEqual(['first', 'mid', 'last', null]);
  });

  // What the engine refuses is not offered: an item at a level above the rounds' highest, rounds that stop below the items'
  // highest, and items that stop below the level a new item starts at, each said on pointing at the radio.
  it('does not offer a radio the engine would refuse, and says why on pointing at it', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    const off = (column: 'Items up to' | 'Rounds up to') =>
      ['1', '2', '3', '4'].map((l) => radio(page, column, l).disabled);
    // Rounds up to the top, items up to 3, a new item starting at 2.
    expect(off('Items up to')).toEqual([true, false, false, false]);
    expect(radio(page, 'Items up to', '1').title).toBe('A new item starts at 2, so items must go up to at least 2');
    expect(off('Rounds up to')).toEqual([true, true, false, false]);
    expect(radio(page, 'Rounds up to', '2').title).toBe('Items go up to 3, so rounds must reach 3');
    take(radio(page, 'Rounds up to', '3'));
    expect(off('Items up to')).toEqual([true, false, false, true]);
    expect(radio(page, 'Items up to', '4').title).toBe('Rounds go up to 3, so no item can be put at 4');
    expect(radio(page, 'Items up to', '3').title).toBe('Items may be put at levels 1 to 3');
    expect(radio(page, 'Rounds up to', '4').title).toBe('Rounds run at levels 1 to 4');
  });

  // The page does not let a refused pair be saved: radios the engine would refuse are taken as well as those it would not,
  // in an order that meets each refusal (items below the level a new item starts at, rounds below the items', items above
  // the rounds'), and no radio taken leaves a pair the engine refuses.
  it('never reaches a pair of highest levels the engine refuses, whichever the order the radios are taken in', async () => {
    const s = settingsSource(withFourLevels());
    const page = draw(s.source);
    await settle();
    const at = (column: 'Items up to' | 'Rounds up to') =>
      Number(['1', '2', '3', '4'].find((l) => radio(page, column, l).checked));
    // A new item starts at 2 in the fixture.
    const taken: ['Items up to' | 'Rounds up to', string][] = [
      ['Items up to', '1'],
      ['Items up to', '2'],
      ['Rounds up to', '1'],
      ['Rounds up to', '2'],
      ['Items up to', '3'],
      ['Items up to', '4'],
      ['Rounds up to', '3'],
      ['Items up to', '3'],
      ['Rounds up to', '2'],
      ['Rounds up to', '1'],
    ];
    for (const [column, level] of taken) {
      take(radio(page, column, level));
      expect(at('Items up to'), `after ${column} ${level}: items from the level new items start at`).toBeGreaterThanOrEqual(2);
      expect(at('Items up to'), `after ${column} ${level}: items no higher than the rounds'`).toBeLessThanOrEqual(
        at('Rounds up to'),
      );
    }
    expect(radio(page, 'Items up to', '3').checked).toBe(true);
    expect(radio(page, 'Rounds up to', '3').checked).toBe(true);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([
      { key: 'agents.highest_level', value: '3' },
    ]);
  });

  // A change not saved is marked on the radio, on the level's number and in the bar, which names it.
  it('marks a highest level not saved on its radio and its row, and puts it in the bar under its name', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    expect(dock(page)).toBeNull();
    take(radio(page, 'Items up to', '2'));
    expect(radio(page, 'Items up to', '2').closest('.radio-ground')?.classList.contains('unsaved')).toBe(true);
    expect(cells(rows(page)[1])[0].classList.contains('unsaved-row')).toBe(true);
    expect(cells(rows(page)[0])[0].classList.contains('unsaved-row')).toBe(false);
    expect(listed(page)).toEqual([expect.stringContaining('Items go up to level')]);
  });

  // The column of what the lines above their item run at: the level, for an item at each level, and the top level and the
  // levels no item is put at have none.
  it('says what the lines above their item run at for an item at each level, and none for the levels no item is at', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    const runAt = () => rows(page).map((r) => cells(r)[3].textContent);
    expect(runAt()).toEqual(['2', '3', '4', '—']);
    expect(cells(rows(page)[3])[3].querySelector('[title]')?.getAttribute('title')).toBe('No item is put at this level');
  });

  // Items up to the top level: the top row says that no level is above it.
  it('says that no level is above the top one, where the items go up to it', async () => {
    const topItems = withFourLevels();
    topItems.tables.find((t) => t.name === 'items')!.keys.find((k) => k.key === 'highest_level')!.written = '"4"';
    const top = draw(settingsSource(topItems).source);
    await settle();
    expect(rows(top).map((r) => cells(r)[3].textContent)).toEqual(['2', '3', '4', '—']);
    expect(cells(rows(top)[3])[3].querySelector('[title]')?.getAttribute('title')).toBe('No level is above 4');
  });

  // Rounds that stop lower hold a line down: unsaved, the new level and the old struck out; saved, the tag that says from where.
  it('shows a line held down by the rounds’ highest as the new level and the old struck out', async () => {
    const page = draw(settingsSource(withFourLevels()).source);
    await settle();
    take(radio(page, 'Rounds up to', '3'));
    const third = cells(rows(page)[2])[3];
    expect(third.querySelector('.mono')?.textContent).toBe('3');
    expect(third.querySelector('.old')?.textContent).toBe('4');
    expect(third.querySelector('.old')?.getAttribute('title')).toBe('Before this change');
    expect(third.querySelector('.settings-tag')).toBeNull();
    // Levels below are not moved by it.
    expect(cells(rows(page)[0])[3].querySelector('.old')).toBeNull();
  });

  it('shows a line held down by the rounds’ highest as held down from the level it was at, once saved', async () => {
    const saved = draw(settingsSource(roundsUpTo(withFourLevels(), '3')).source);
    await settle();
    const held = cells(rows(saved)[2])[3];
    expect(held.querySelector('.mono')?.textContent).toBe('3');
    expect(held.querySelector('.old')).toBeNull();
    expect(held.querySelector('.settings-tag')?.textContent).toBe('held down from 4');
    expect(held.querySelector('.settings-tag')?.getAttribute('title')).toBe('Rounds go no higher than 3');
    expect(cells(rows(saved)[1])[3].querySelector('.settings-tag')).toBeNull();
  });

  // The levels above what rounds go up to have their number and words faint, and nothing more of the row.
  it('draws the levels no round runs at with their number and description faint, and the number says why', async () => {
    const page = draw(settingsSource(roundsUpTo(withFourLevels(), '3')).source);
    await settle();
    const [, , , fourth] = rows(page);
    expect(fourth.className).toBe('above-rounds');
    expect(cells(fourth)[0].className).toContain('dimmable');
    expect(cells(fourth)[5].className).toContain('dimmable');
    expect(cells(fourth)[0].title).toBe('No round runs at 4 while rounds go no higher than 3');
    expect(cells(fourth)[1].className).not.toContain('dimmable');
    expect(cells(fourth)[4].className).not.toContain('dimmable');
    expect(rows(page)[2].className).toBe('');
  });

  // What each level's rounds took in the last 7 days is read from the engine's records of the span that begins seven days
  // before now: the dollars and the rounds, a level with no round at nothing.
  it('says what each level’s rounds took in the last 7 days, of a read of the engine that begins seven days before', async () => {
    const s = spending([
      { level: '1', spent: took(125, 916) },
      { level: '2', spent: took(953, 3879) },
      { level: '3', spent: took(6161, 1) },
    ]);
    const asked: number[][] = [];
    const load = s.source.loadSystem;
    s.source.loadSystem = async (weeks) => {
      asked.push(weeks);
      return load(weeks);
    };
    const before = Date.now();
    const page = draw(s.source);
    await settle();
    expect(rows(page).map((r) => cells(r)[4].textContent)).toEqual([
      '$125 · 916 rounds',
      '$953 · 3,879 rounds',
      '$6,161 · 1 round',
      '$0 · 0 rounds',
    ]);
    expect(asked).toHaveLength(1);
    expect(asked[0]).toHaveLength(1);
    expect(Math.abs(asked[0][0] - (before - 7 * 24 * 60 * 60 * 1000))).toBeLessThan(60_000);
  });

  // A read that fails does not say nothing was spent: the head says it was not read, and each level says so too.
  it('says that the last 7 days could not be read, and shows no spend of nothing, where the read fails', async () => {
    const s = settingsSource(withFourLevels());
    s.source.loadSystem = async () => {
      throw new Error('the engine is away');
    };
    const page = draw(s.source);
    await settle();
    const head = table(page).querySelectorAll('th')[4];
    expect(head.textContent).toBe('Last 7 days not read');
    expect(head.querySelector('[role="alert"]')?.getAttribute('title')).toBe('The last 7 days could not be read: the engine is away');
    expect(rows(page).map((r) => cells(r)[4].textContent)).toEqual(['—', '—', '—', '—']);
    expect(table(page).textContent).not.toContain('$0');
  });

  // While the read is under way, the column stands at its place with a mark that holds it.
  it('stands each level’s spend as an ellipsis while the last 7 days are read', async () => {
    const s = settingsSource(withFourLevels());
    let release: () => void = () => undefined;
    s.source.loadSystem = (weeks) =>
      new Promise((resolve) => {
        release = () => resolve({ ...fixtureSystem(weeks), byLevel: [] });
      });
    const page = draw(s.source);
    await settle();
    expect(rows(page).map((r) => cells(r)[4].textContent)).toEqual(['…', '…', '…', '…']);
    expect(cells(rows(page)[0])[4].querySelector('[title]')?.getAttribute('title')).toBe('Reading the last 7 days');
    release();
    await settle();
    expect(cells(rows(page)[0])[4].textContent).toBe('$0 · 0 rounds');
  });

  // A level's words are a box the page shows as words: typing in it is a change, named in the bar.
  it('lets a level’s description be changed in its box, and names it in the bar', async () => {
    const s = settingsSource(withFourLevels());
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.levels.1.desc'), 'Small work');
    expect(box(page, 'agents.levels.1.desc').className).toContain('unsaved');
    expect(listed(page)).toEqual([expect.stringContaining('Level 1 is for')]);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([{ key: 'agents.levels.1.desc', value: 'Small work' }]);
  });
});

describe("the Settings view's Levels section: a table for each agents' program", () => {
  const programs = (page: ParentNode) => [...levels(page).querySelectorAll<HTMLElement>('.program-levels')];
  const programRows = (program: Element) => [...program.querySelectorAll('tbody tr')];

  // Each program has its own table with its name, the tag that says whether it runs the rounds, and the words that say
  // whether it reports their cost. The tag is the account's, so none is said before the accounts are read.
  it('has a table for each program, with the tag of whether it is the one in use or has no account, and what it says of cost', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    const [claude, codex] = programs(page);
    expect(programs(page).map((p) => p.querySelector('.program-head b')?.textContent)).toEqual(['claude', 'codex']);
    expect(claude.querySelector('.program-head')?.textContent).toBe(
      'claudein usereports what each round costs, so no prices are setRefresh models',
    );
    expect(codex.querySelector('.program-head')?.textContent).toBe(
      'codexno account yetreports no cost, so the engine works it out from these pricesRefresh models',
    );
    expect([...codex.querySelectorAll('th')].map((h) => h.textContent)).toEqual([
      'Level',
      'Model',
      'Effort',
      'Price in · cached · out ($ a million tokens)',
      'Compact at',
    ]);
  });

  it('says of a program with an account that is not in use neither tag, and none before the accounts are read', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    s.accounts = withCodex();
    const page = draw(s.source);
    await settle();
    const [claude, codex] = programs(page);
    expect(claude.querySelector('.settings-tag')?.textContent).toBe('in use');
    expect(codex.querySelector('.settings-tag')).toBeNull();
    cleanUp();
    const late = settingsSource(fixtureSettingsWithCodex());
    late.source.loadAccounts = () => new Promise(() => undefined);
    const waiting = draw(late.source);
    await settle();
    expect(programs(waiting).map((p) => p.querySelector('.settings-tag'))).toEqual([null, null]);
  });

  // The account is read as the engine says accounts changed: pressing Use on an account of another program moves the tag.
  it('moves the tag of the program in use as the accounts change', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    s.accounts = withCodex();
    const page = draw(s.source, s.works);
    await settle();
    s.accounts = { ...withCodex(), inUse: 'spare' };
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    const [claude, codex] = programs(page);
    expect(claude.querySelector('.settings-tag')).toBeNull();
    expect(codex.querySelector('.settings-tag')?.textContent).toBe('in use');
  });

  // A program that reports cost sets no prices: each row says so in the price column, none of them one cell standing over
  // the rows; one that does not has three boxes, with the numbers as the file writes them.
  it('shows a dash in the price column of every row of a program that reports cost, and three boxes of the prices as the file writes them for one that does not', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const [claude, codex] = programs(page);
    for (const row of programRows(claude)) {
      expect(cells(row)).toHaveLength(5);
      expect(cells(row)[3].textContent).toBe('—');
      expect(cells(row)[3].hasAttribute('rowspan')).toBe(false);
      expect(cells(row)[3].title).toBe('claude reports what each round costs, so no prices are set');
    }
    const boxes = (n: number) => [...cells(programRows(codex)[n])[3].querySelectorAll('input')].map((i) => i.value);
    expect(boxes(0)).toEqual(['0.10', '0.01', '0.50']);
    expect(boxes(2)).toEqual(['2.0', '0.1', '10']);
    expect(box(codex, 'agents.programs.codex.prices."gpt-6.2-sol".input').getAttribute('inputmode')).toBe('decimal');
  });

  it('gives a level its model as a pick of the models the program says and the file names, whose width is cut, and accepts an exact session limit', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const [claude, codex] = programs(page);
    const pick = box(claude, 'agents.programs.claude.models.2') as unknown as HTMLSelectElement;
    expect([...pick.options].map((o) => o.textContent)).toEqual([
      'claude-opus-5-6',
      'claude-sonnet-5-6',
      'claude-haiku-5-5',
      'claude-sonnet-5-5',
      'claude-opus-5-5',
    ]);
    expect(pick.value).toBe('claude-sonnet-5-5');
    expect([...(box(codex, 'agents.programs.codex.models.1') as unknown as HTMLSelectElement).options].map((o) => o.textContent)).toEqual([
      'gpt-6.9-new',
      'gpt-6.2-sol',
      'gpt-6-luna',
      'gpt-6.1-terra',
    ]);
    expect(page.querySelectorAll('[aria-label$=".new_session_at"]')).toHaveLength(3);
    expect(programs(page).every((p) => !p.querySelector('.session-limit[aria-label*="new_session_at"]'))).toBe(true);
    const fresh = box(page, 'agents.levels.1.new_session_at');
    expect(fresh.placeholder).toBe('Continue');
    type(fresh, '99999');
    expect(fresh.getAttribute('aria-invalid')).toBe('true');
    expect(save(page).disabled).toBe(true);
    type(fresh, '210500');
    expect(fresh.getAttribute('aria-invalid')).toBe('false');
    expect(fresh.className).toContain('unsaved');
    expect(listed(page)).toEqual([expect.stringMatching(/Level 1 new session at.*Continue.*210500/)]);
  });

  // Each program's row of a level has a pick of its own effort beside the model, among the efforts the engine names, and a
  // change of one is that program's alone. Fails where the pick is missing, offers other words, or sets the other program's.
  it('gives a level of each program an effort beside its model, and saves the one changed', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    const [claude, codex] = programs(page);
    const pick = (program: Element, name: string, level: string) =>
      box(program, `agents.programs.${name}.efforts.${level}`) as unknown as HTMLSelectElement;
    expect(['1', '2', '3'].map((l) => pick(claude, 'claude', l).value)).toEqual(['xhigh', 'medium', 'high']);
    expect(['1', '2', '3'].map((l) => pick(codex, 'codex', l).value)).toEqual(['low', 'medium', 'xhigh']);
    expect([...pick(claude, 'claude', '2').options].map((o) => o.value)).toEqual(['low', 'medium', 'high', 'xhigh', 'max']);
    expect(cells(programRows(claude)[1])[2].querySelector('select')).toBe(pick(claude, 'claude', '2'));
    type(pick(claude, 'claude', '3'), 'medium');
    expect(pick(claude, 'claude', '3').className).toContain('unsaved');
    expect(listed(page)).toEqual([expect.stringContaining('claude, level 3 effort')]);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([{ key: 'agents.programs.claude.efforts.3', value: 'medium' }]);
  });

  it('saves an override and clears another to the model default without changing the shared session limit', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    const [claude, codex] = programs(page);
    const compact = box(codex, 'agents.programs.codex.compact_at.1');
    expect(compact.placeholder).toBe('Model default');
    expect(compact.value).toBe('');
    type(compact, '210500');
    type(box(claude, 'agents.programs.claude.compact_at.1'), '');
    expect(listed(page).join(' ')).toContain('Model default');
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([
      { key: 'agents.programs.claude.compact_at.1', value: null },
      { key: 'agents.programs.codex.compact_at.1', value: 210500 },
    ]);
  });

  it('keeps a cleared limit blank after saving even while the old limit is still running', async () => {
    const data = fixtureSettingsWithCodex();
    const limit = (level: string) => data.tables.find((t) => t.name === `agents.levels.${level}`)!.keys.find((k) => k.key === 'new_session_at')!;
    limit('1').running = '244800';
    limit('2').written = '450000';
    const s = settingsSource(data);
    const page = draw(s.source);
    await settle();
    const fresh = box(page, 'agents.levels.1.new_session_at');
    expect(fresh.value).toBe('');
    expect(fresh.placeholder).toBe('Continue');
    expect(fresh.title).toContain('The engine still uses 244800 tokens: what the file gives is not in force.');
    expect(dock(page)).toBeNull();
    const other = box(page, 'agents.levels.2.new_session_at');
    type(other, '');
    expect(listed(page).join(' ')).toContain('Continue');
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([{ key: 'agents.levels.2.new_session_at', value: null }]);
  });

  // A level no round runs at is dimmed in each program's table: its number only, as in the table of levels.
  it('dims the number of a level no round runs at in each program’s table, saying why', async () => {
    const page = draw(settingsSource(roundsUpTo(fixtureSettingsWithCodex(), '2')).source);
    await settle();
    for (const program of programs(page)) {
      const rows3 = programRows(program);
      expect(rows3[2].className).toBe('above-rounds');
      expect(cells(rows3[2])[0].title).toBe('No round runs at 3 while rounds go no higher than 2');
      expect(rows3[1].className).toBe('');
    }
  });

  // Where the page is wide the two tables stand side by side in the two blocks that can be dragged; one program has none.
  it('puts two programs in the two blocks of a section, and one program in a table of its own', async () => {
    const two = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    expect(levels(two).querySelectorAll('.settings-two-first .program-levels, .settings-two-second .program-levels')).toHaveLength(2);
    cleanUp();
    const one = draw(settingsSource().source);
    await settle();
    expect(levels(one).querySelector('.settings-two')).toBeNull();
    expect(programs(one)).toHaveLength(1);
  });

  // The model a program says and the file does not name is picked like any other, and there is nothing to type a model in.
  it('offers the models the program says before those only the file names, and saves the one picked', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    const claude = programs(page)[0];
    const pick = box(claude, 'agents.programs.claude.models.1') as unknown as HTMLSelectElement;
    type(pick, 'claude-sonnet-5-6');
    expect(listed(page)).toEqual([expect.stringContaining('claude, level 1 model')]);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([{ key: 'agents.programs.claude.models.1', value: 'claude-sonnet-5-6' }]);
  });

  // An effort is picked among those its model runs at, as the program says: a level moved to a model that does not run at
  // the effort it has says so, and any effort may be picked for a model the program says nothing of.
  it('offers a level the efforts its model runs at, and marks one it does not run at', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const claude = programs(page)[0];
    const effort = () => box(claude, 'agents.programs.claude.efforts.1') as unknown as HTMLSelectElement;
    expect(effort().value).toBe('xhigh');
    expect(effort().getAttribute('aria-invalid')).toBe('false');
    type(box(claude, 'agents.programs.claude.models.1'), 'claude-sonnet-5-6');
    expect([...effort().options].map((o) => o.value)).toEqual(['xhigh', 'low', 'medium', 'high']);
    expect(effort().getAttribute('aria-invalid')).toBe('true');
    expect(effort().title).toBe('claude-sonnet-5-6 does not run at the effort xhigh: pick another');
    type(effort(), 'high');
    expect(effort().getAttribute('aria-invalid')).toBe('false');
    expect([...effort().options].map((o) => o.value)).toEqual(['low', 'medium', 'high']);
  });

  // The button asks the program again: its new models are there to pick, no level is changed by it, and a program that
  // gives no list leaves the models it gave before, with why beside the button.
  it('asks a program its models again on Refresh models, changing no level, and keeps the last list where it says none', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    expect(s.modelsAsked, 'both had said their models before the page was opened').toEqual([]);
    const claude = programs(page)[0];
    const button = () => [...claude.querySelectorAll('button')].find((b) => b.textContent === 'Refresh models')!;
    const offered = () =>
      [...(box(claude, 'agents.programs.claude.models.1') as unknown as HTMLSelectElement).options].map((o) => o.value);
    s.models = async (program) => ({ program, models: [{ name: 'claude-opus-6', efforts: ['low'] }], saidAt: 1, failed: null });
    act(() => button().click());
    expect(button().disabled).toBe(true);
    await settle();
    expect(s.modelsAsked).toEqual(['claude']);
    expect(button().disabled).toBe(false);
    expect(offered()).toEqual(['claude-opus-6', 'claude-haiku-5-5', 'claude-sonnet-5-5', 'claude-opus-5-5']);
    expect(dock(page)).toBeNull();
    s.models = async () => {
      throw new Error('the engine does not answer');
    };
    act(() => button().click());
    await settle();
    expect(claude.querySelector('.program-head [role="alert"]')?.textContent).toBe(
      'The models were not refreshed: the engine does not answer',
    );
    expect(offered()).toContain('claude-opus-6');
  });

  // Fails where the owner must press the button before a model can be picked, or where a program the file has no table of,
  // which may not be installed, is asked unbidden.
  it('asks each program the file has a table of, and that said nothing yet, once as the page opens', async () => {
    const unasked = fixtureSettingsWithUnwrittenCodex();
    unasked.models = [];
    const s = settingsSource(unasked);
    const page = draw(s.source);
    await settle();
    expect(s.modelsAsked).toEqual(['claude']);
    const pick = box(programs(page)[0], 'agents.programs.claude.models.1') as unknown as HTMLSelectElement;
    expect([...pick.options].map((o) => o.value)).toContain('claude-opus-5-6');
  });

  // The prices are the model's: levels that run one model draw its three boxes once, in the first of them, and each later
  // level says where they are, so that no price has two boxes.
  it('draws the prices of a model once where several levels have it, and the later levels say in which row', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const codex = programs(page)[1];
    type(box(codex, 'agents.programs.codex.models.2'), 'gpt-6-luna');
    type(box(codex, 'agents.programs.codex.models.3'), 'gpt-6-luna');
    const second = cells(programRows(codex)[1])[3];
    expect(second.querySelectorAll('input')).toHaveLength(0);
    expect(second.textContent).toBe('as level 1');
    expect(second.querySelector('[title]')?.getAttribute('title')).toBe(
      "The prices are the model's: they are set in the row of level 1, which has it first",
    );
    expect(codex.querySelectorAll('[aria-label="agents.programs.codex.prices.gpt-6-luna.input"]')).toHaveLength(1);
    // The model the first level has is changed: the later levels' prices are the boxes of the first now.
    type(box(codex, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    expect(cells(programRows(codex)[0])[3].querySelectorAll('input')).toHaveLength(3);
  });

  // A level given a model the file gives no prices of opens its three prices beside it, to be written with it, and the bar
  // holds the save back until they are given.
  it('opens the three prices of a model the file gives none of, holds the save back until they are given, and closes them where the model is given back', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const codex = programs(page)[1];
    const sol = 'agents.programs.codex.prices."gpt-6.9-new"';
    type(box(codex, 'agents.programs.codex.models.1'), 'gpt-6.9-new');
    expect(
      [...cells(programRows(codex)[0])[3].querySelectorAll('input')].map((i) => [i.getAttribute('aria-label'), i.value, i.placeholder]),
    ).toEqual([
      [`${sol}.input`, '', 'to give'],
      [`${sol}.cached`, '', 'to give'],
      [`${sol}.output`, '', 'to give'],
    ]);
    expect(save(page).disabled).toBe(true);
    expect([...dock(page)!.querySelectorAll('.failed')].map((l) => l.textContent)).toEqual(
      ['in', 'cached', 'out'].map((p) => `gpt-6.9-new price, ${p}: still to be given`),
    );
    // Given back a model the file gives prices of, the level opens none, and nothing is changed.
    type(box(codex, 'agents.programs.codex.models.1'), 'gpt-6-luna');
    expect(box(codex, `${sol}.input`)).toBeNull();
    expect(dock(page)).toBeNull();
  });

  it('saves a level changed to a model the file gives no prices of together with its three prices, in one request', async () => {
    const s = settingsSource(fixtureSettingsWithCodex());
    const page = draw(s.source);
    await settle();
    const codex = programs(page)[1];
    const sol = 'agents.programs.codex.prices."gpt-6.9-new"';
    type(box(codex, 'agents.programs.codex.models.1'), 'gpt-6.9-new');
    type(box(codex, `${sol}.input`), '1.25');
    type(box(codex, `${sol}.cached`), '0.125');
    type(box(codex, `${sol}.output`), '10');
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent[0].set).toEqual([
      { key: 'agents.programs.codex.models.1', value: 'gpt-6.9-new' },
      { key: `${sol}.input`, value: 1.25 },
      { key: `${sol}.cached`, value: 0.125 },
      { key: `${sol}.output`, value: 10 },
    ]);
  });

  // A program the engine registers and the file has no table of is drawn as the others are, its table to be given: its head says
  // the file has none, and each box of its levels is empty and says it is still to be given, nothing being changed by it.
  // Fails where the program has no table on the page, where the tag is missing or is on a program the file has a table of, or
  // where an empty box says nothing.
  it('draws the table of a program the file has none of, to be given', async () => {
    const page = draw(settingsSource(fixtureSettingsWithUnwrittenCodex()).source);
    await settle();
    expect(programs(page).map((p) => p.getAttribute('aria-label'))).toEqual(['claude levels', 'codex levels']);
    const [claude, codex] = programs(page);
    expect(claude.querySelector('.program-head')?.textContent).not.toContain('no table in the file');
    const tag = [...codex.querySelectorAll('.program-head .settings-tag')].find((t) => t.textContent === 'no table in the file');
    expect(tag?.getAttribute('title')).toBe(
      'The file has no table of codex: give its command (in Others), the model and effort of each level, and the prices of each model, and save them together',
    );
    for (const level of ['1', '2', '3']) {
      const pick = box(codex, `agents.programs.codex.models.${level}`) as unknown as HTMLSelectElement;
      expect(pick.selectedOptions[0].textContent).toBe('to give');
      const effort = box(codex, `agents.programs.codex.efforts.${level}`) as unknown as HTMLSelectElement;
      expect(effort.selectedOptions[0].textContent).toBe('to give');
      expect(box(page, `agents.levels.${level}.new_session_at`).placeholder).toBe('Continue');
    }
    expect(box(page, 'agents.programs.codex.command').value).toBe('');
    expect(dock(page)).toBeNull();
  });

  // What is given of such a program (its command in Others, a model, an effort and a context of a level, the prices of the model) is
  // saved in one request, and the save is held back until the prices are given. Fails where a key given is not in the one
  // request, or the save is not held back for the prices. One level and no project, so that the test draws no more than it must.
  it('saves what is given of a program the file has none of in one request, held back until the prices of its model are given', async () => {
    const one = fixtureSettingsWithUnwrittenCodex();
    one.levels = ['1'];
    one.projects = [];
    const s = settingsSource(one);
    const page = draw(s.source);
    await settle();
    const codex = programs(page)[1];
    type(box(page, 'agents.programs.codex.command'), 'codex');
    type(box(codex, 'agents.programs.codex.models.1'), 'gpt-6-luna');
    type(box(codex, 'agents.programs.codex.efforts.1'), 'low');
    type(box(page, 'agents.levels.1.new_session_at'), '100000');
    const price = 'agents.programs.codex.prices.gpt-6-luna';
    expect(save(page).disabled, 'the prices of the model are still to be given').toBe(true);
    for (const [name, value] of [['input', '1.25'], ['cached', '0.125'], ['output', '10']]) type(box(codex, `${price}.${name}`), value);
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toHaveLength(1);
    const sent = [...s.sent[0].set].sort((a, b) => a.key.localeCompare(b.key));
    expect(sent).toEqual(
      [
        { key: 'agents.programs.codex.command', value: 'codex' },
        { key: 'agents.levels.1.new_session_at', value: 100000 },
        { key: 'agents.programs.codex.models.1', value: 'gpt-6-luna' },
        { key: 'agents.programs.codex.efforts.1', value: 'low' },
        { key: `${price}.cached`, value: 0.125 },
        { key: `${price}.input`, value: 1.25 },
        { key: `${price}.output`, value: 10 },
      ].sort((a, b) => a.key.localeCompare(b.key)),
    );
  });

  // A price typed that is no number is said in the section, by its key, and its box is marked; the bar holds the save back.
  it('says in the section which price is wrong and marks its box, and holds the save back', async () => {
    const page = draw(settingsSource(fixtureSettingsWithCodex()).source);
    await settle();
    const codex = programs(page)[1];
    const key = 'agents.programs.codex.prices.gpt-6-luna.input';
    expect(levels(page).querySelector('[role="alert"]')).toBeNull();
    type(box(codex, key), 'abc');
    expect(box(codex, key).getAttribute('aria-invalid')).toBe('true');
    expect(box(codex, key).title).toBe(`${key} is a number of dollars a million tokens, none below nothing`);
    expect([...levels(page).querySelectorAll('ul[role="alert"] li')].map((l) => l.textContent)).toEqual([
      `${key} is a number of dollars a million tokens, none below nothing`,
    ]);
    expect(save(page).disabled).toBe(true);
    type(box(codex, key), '0.2');
    expect(box(codex, key).getAttribute('aria-invalid')).toBe('false');
    expect(levels(page).querySelector('[role="alert"]')).toBeNull();
  });
});
