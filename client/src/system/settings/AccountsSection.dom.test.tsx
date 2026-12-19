// @vitest-environment happy-dom
import '../../dom-setup';

import { act } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';

import type { AccountDone, AccountMove, AccountUsage, AccountsPage } from '../api';
import { fixtureAccounts, fixtureSettingsOfAccounts } from '../fixtures';
import {
  DONE,
  accountBox,
  accountRows,
  box,
  button,
  buttons,
  cleanUp,
  pageOfThisFile,
  dock,
  dockButton,
  draw,
  save,
  settingsSource,
  settle,
  storedText,
  type,
  withCodex,
  withLogin,
} from './harness';

afterEach(cleanUp);

// The tests of the accounts look at the rows of the accounts and the bar at the foot: the file's `owner` table is the one key
// of the page the bar needs a change of.
pageOfThisFile({ sections: [], keys: ['owner.'] });

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

const quiet: AccountUsage = { windows: [], readAt: null, looking: false, failed: null, notRead: null, cannotRun: false };

/// An account as the page lists it.
type Row = AccountsPage['accounts'][number];

const week = (own: Partial<AccountUsage['windows'][number]> = {}) => ({
  name: 'seven_day',
  utilization: 0.5,
  resets: Date.UTC(2026, 10, 19, 12) + 2 * DAY,
  allowed: true,
  refused: false,
  lapses: true,
  ...own,
});

/// A share as the cell of an account whose usage was read shows it: the share, then when it was read, `as of 11:57`, with
/// its day where that is not the day the page is read on.
const READ_SHARE = (share: string) => new RegExp(`^${share} as of (\\d\\d-\\d\\d )?\\d\\d:\\d\\d$`);

/// The button in the first cell of a row, and the cells after it.
const useOf = (row: Element) => row.children[0].querySelector('button') as HTMLButtonElement;
const cell = (row: Element, n: number) => row.children[n] as HTMLElement;

const changedAccounts = { works: [], items: false, copies: false, accounts: true, observations: false };

describe("the Settings view's accounts", () => {
  it('lists the accounts in a table: the button at the left, the program, how much of the week is used and when it resets', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    const heads = [...page.querySelectorAll('table[aria-label="The accounts"] thead th')].map((h) => h.textContent);
    expect(heads).toEqual(['', 'Account', 'Program', 'Used this week', 'Ceiling', 'Resets', 'Open to moves', '']);
    expect(rows.map((r) => cell(r, 1).querySelector('.mono')?.textContent)).toEqual(['work', 'home', 'old']);
    expect(rows.map((r) => cell(r, 2).textContent)).toEqual(['claude', 'claude', 'claude']);
    // The account in use is a button that says so and cannot be pressed; the others say Use.
    const inUse = useOf(rows[0]);
    expect([inUse.textContent, inUse.disabled, inUse.classList.contains('button-taken')]).toEqual(['In use', true, true]);
    expect(inUse.title).toBe('The agents run under work');
    expect(useOf(rows[2]).textContent).toBe('Use');
    expect(useOf(rows[2]).disabled).toBe(false);
    // Used: a bar of the week's share and the share; a bar is drawn for none that is not said.
    const used = cell(rows[0], 3);
    expect(used.textContent).toMatch(READ_SHARE('67%'));
    const bar = used.querySelector('[role="meter"]') as HTMLElement;
    expect([bar.getAttribute('aria-valuenow'), (bar.querySelector('.meter-fill') as HTMLElement).style.width]).toEqual([
      '67',
      '67%',
    ]);
    expect(bar.classList.contains('meter-neutral')).toBe(true);
    // Each window the service named, by its own name, on pointing.
    expect(used.title.split('\n')).toEqual([
      expect.stringMatching(/^five_hour 20% · resets in (2h 0m|1h 59m) \(\d\d-\d\d \d\d:\d\d\)$/),
      expect.stringMatching(/^seven_day 67% · resets in (4d 0h|3d 23h) \(\d\d-\d\d \d\d:\d\d\)$/),
    ]);
    // Resets: a bar of the share of the week left, in the accent, how long and when.
    const resets = cell(rows[0], 5);
    expect(resets.querySelector('.num')?.textContent).toMatch(/^(4d 0h|3d 23h)$/);
    expect(resets.querySelector('.mono')?.textContent).toMatch(/^\d\d-\d\d \d\d:\d\d$/);
    const left = resets.querySelector('[role="meter"]') as HTMLElement;
    expect(left.classList.contains('meter-accent')).toBe(true);
    expect(Number.parseFloat((left.querySelector('.meter-fill') as HTMLElement).style.width)).toBeCloseTo((4 / 7) * 100, 0);
    // An account the service said nothing of says so, with no bar.
    expect(cell(rows[2], 3).textContent).toBe('not seen');
    expect(cell(rows[2], 3).querySelector('[role="meter"]')).toBeNull();
    expect(cell(rows[2], 5).textContent).toBe('—');
    // The token added 350 days ago ends within a month: its row says so, in the look of a warning.
    expect(cell(rows[2], 1).querySelector('.warn-text')?.textContent).toMatch(/^ · its token ends in (15d 0h|14d 23h)$/);
    expect(cell(rows[0], 1).querySelector('.warn-text')).toBeNull();
    expect(cell(rows[0], 1).title).toMatch(/^Added [-\d]+ [:\d]+; its token lasts until [-\d]+ [:\d]+\.$/);
    // Nothing of when the service said it, and no line that says no account is in use.
    expect(page.textContent).not.toContain('Said by the service');
    expect(page.textContent).not.toContain('No account is');
    // Remove: none on the row of the account in use. A ceiling is set in its box, with no button of its own.
    expect(buttons(rows[0] as HTMLElement)).toEqual(['In use', 'On', 'Off']);
    expect(buttons(rows[1] as HTMLElement)).toEqual(['Use', 'On', 'Off', 'Remove']);
    expect(buttons(rows[2] as HTMLElement)).toEqual(['Use', 'On', 'Off', 'Remove']);
  });

  // Each ceiling stands in its account's row without a press: a box with the percentage saved, or empty with `none` in
  // it where none is set, and `%` after it, the window's name before each box only where the account has more than one;
  // a reading that is unavailable hides no ceiling. Fails where a ceiling is shown only on a press, where an unread
  // usage hides it, or where a window is named while it is the only one.
  it("shows each ceiling saved in its account's row, in a box, the window named only where there are more", async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    const [work, home, old] = base.accounts;
    s.accounts = {
      ...base,
      accounts: [
        { ...work, ceilings: [{ window: 'five_hour', percent: 50 }] },
        home,
        {
          ...old,
          usage: { ...quiet, notRead: 'The app-server gave no answer' },
          ceilings: [{ window: 'seven_day', percent: 90 }],
        },
      ],
    };
    const page = draw(s.source, s.works);
    await settle();
    const rows = accountRows(page);
    const ceilings = (row: Element) => [...cell(row, 4).querySelectorAll('input')].map((b) => [b.value, b.placeholder]);
    const names = (row: Element) => [...cell(row, 4).querySelectorAll('.muted')].map((n) => n.textContent);
    // `work` reports two windows: each box is named, and the weekly one, with no ceiling, is empty.
    expect(ceilings(rows[0])).toEqual([['50', 'none'], ['', 'none']]);
    expect(names(rows[0])).toEqual(['five-hour ', 'weekly ']);
    // `home` reports its week alone, with no ceiling; `old`'s usage was not read, and its weekly ceiling stands all the
    // same.
    expect(ceilings(rows[1])).toEqual([['', 'none']]);
    expect(cell(rows[1], 4).textContent).toBe(' %');
    expect(ceilings(rows[2])).toEqual([['90', 'none']]);
    expect(names(rows[2])).toEqual([]);
    const ninety = box(page, 'old weekly ceiling in percent');
    expect(ninety.title).toBe(
      'old weekly ceiling in percent: from this share of the window used, the engine starts no new round under old. ' +
        'Empty for none; saved with the page.',
    );
    expect([ninety.getAttribute('aria-invalid'), ninety.classList.contains('unsaved')]).toEqual(['false', false]);
    expect(dock(page)).toBeNull();
  });

  /// The page of an engine whose account `work` has a weekly ceiling of `percent`, 90% unless a test says another, which a save
  /// gives or clears as the engine does.
  async function withCeiling(percent = 90) {
    const s = settingsSource(fixtureSettingsOfAccounts());
    const base = fixtureAccounts();
    const [work, ...others] = base.accounts;
    s.accounts = { ...base, accounts: [{ ...work, ceilings: [{ window: 'seven_day', percent }] }, ...others] };
    s.answer = async (asked) => {
      if (asked.kind !== 'setUsageCeiling') throw new Error('expected a ceiling');
      const ceilings = asked.percent === null ? [] : [{ window: asked.window, percent: asked.percent }];
      const accounts = s.accounts.accounts.map((a) => (a.name === asked.name ? { ...a, ceilings } : a));
      s.accounts = { ...s.accounts, accounts };
      return DONE;
    };
    const page = draw(s.source, s.works);
    await settle();
    const weekly = () => box(page, 'work weekly ceiling in percent');
    return { s, page, weekly };
  }

  // A ceiling typed is a change not saved, like a key of the file: nothing is sent as it is typed, the bar lists it
  // from the ceiling saved to the one typed, its box and row are marked, Undo takes it back, a value that is no
  // percentage from 0 to 100 holds Save back and says why under the table, and Save gives the engine the ceiling, an
  // empty box clearing it, writes nothing into the file and reads the accounts again. Fails where typing sends
  // anything, where a wrong value can be saved, or where a save sends no ceiling, the wrong one, or writes the file.
  it('lists a ceiling typed in the bar as a change not saved, and takes it back with Undo, and holds Save back for a value that is no percentage', async () => {
    const { s, page, weekly } = await withCeiling();
    const listed = () =>
      [...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent));
    type(weekly(), '92');
    expect(s.asked).toEqual([]);
    const says = dock(page)!.querySelector('.dock-says')?.textContent;
    expect(says).toBe('1 change not saved · all take effect when saved');
    act(() => dockButton(page, 'Show changes').click());
    expect(listed()).toEqual([['work weekly ceiling', '90% → 92%', 'when saved', 'Undo']]);
    expect(weekly().classList.contains('unsaved')).toBe(true);
    expect(cell(accountRows(page)[0], 0).classList.contains('unsaved-row')).toBe(true);
    // Undo takes it back to the ceiling saved.
    act(() => dock(page)!.querySelector<HTMLButtonElement>('tbody button')!.click());
    expect(weekly().value).toBe('90');
    expect(dock(page)).toBeNull();
    // A value that is no percentage from 0 to 100 is marked, said under the table, and holds Save back.
    type(weekly(), '150');
    expect([weekly().getAttribute('aria-invalid'), weekly().title]).toEqual([
      'true',
      'Enter a percentage from 0 to 100',
    ]);
    expect(page.querySelector('.accounts ul.failed')?.textContent).toBe(
      'work weekly ceiling is a percentage from 0 to 100',
    );
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toBe('A value is not one the key may have');
  });

  it('gives the engine the ceiling typed with Save, and writes nothing into the file', async () => {
    const { s, page, weekly } = await withCeiling();
    type(weekly(), '92');
    act(() => save(page).click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'setUsageCeiling', name: 'work', window: 'seven_day', percent: 92 }]);
    expect(s.sent).toEqual([]);
    expect(page.querySelector('.said')?.textContent).toBe("Set work's weekly ceiling to 92%.");
    expect(dock(page)).toBeNull();
    expect([weekly().value, weekly().classList.contains('unsaved')]).toEqual(['92', false]);
  });

  // Emptied and saved, the ceiling is cleared.
  it('clears the ceiling of an account where its box is emptied and saved', async () => {
    const { s, page, weekly } = await withCeiling(92);
    const listed = () =>
      [...dock(page)!.querySelectorAll('tbody tr')].map((r) => [...r.children].map((c) => c.textContent));
    type(weekly(), '');
    act(() => dockButton(page, 'Show changes').click());
    expect(listed()).toEqual([['work weekly ceiling', '92% → none', 'when saved', 'Undo']]);
    act(() => save(page).click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'setUsageCeiling', name: 'work', window: 'seven_day', percent: null }]);
    expect(page.querySelector('.said')?.textContent).toBe("Cleared work's weekly ceiling.");
    expect([weekly().value, weekly().placeholder]).toEqual(['', 'none']);
  });

  // One Save writes the file's keys and gives the engine the ceilings; a save of ceilings alone writes nothing into the
  // file, so changes not committed in it do not hold it back. A ceiling typed stays through a reload, and one the
  // engine refuses stays in the draft, its refusal said in the bar. Fails where a ceiling is written into the file,
  // where the file's state holds back a save that does not write it, or where a ceiling typed or refused is lost.
  it('keeps a ceiling typed through a reload, and is not held back by changes not committed in the file', async () => {
    const s = settingsSource({ ...fixtureSettingsOfAccounts(), git: { committed: false } });
    const page = draw(s.source, s.works);
    await settle();
    type(box(page, 'home weekly ceiling in percent'), '80');
    expect(save(page).disabled).toBe(false);
    // Drawn anew, as on a reload: what was typed is there still.
    const again = draw(s.source, s.works);
    await settle();
    expect(box(again, 'home weekly ceiling in percent').value).toBe('80');
  });

  it('keeps a ceiling the engine refuses in the draft, and says why in the bar', async () => {
    const s = settingsSource({ ...fixtureSettingsOfAccounts(), git: { committed: false } });
    s.answer = async () => {
      throw new Error('the store is read-only');
    };
    const page = draw(s.source, s.works);
    await settle();
    type(box(page, 'home weekly ceiling in percent'), '80');
    act(() => save(page).click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'setUsageCeiling', name: 'home', window: 'seven_day', percent: 80 }]);
    expect([...dock(page)!.querySelectorAll('[role="alert"]')].map((a) => a.textContent)).toEqual([
      'Refused: home weekly ceiling: the store is read-only',
    ]);
    expect(box(page, 'home weekly ceiling in percent').value).toBe('80');
  });

  it('saves the ceilings with the keys of the file in one Save, with the file committed', async () => {
    const s2 = settingsSource(fixtureSettingsOfAccounts());
    const page2 = draw(s2.source, s2.works);
    await settle();
    type(box(page2, 'home weekly ceiling in percent'), '75');
    type(box(page2, 'owner.language'), 'English');
    act(() => save(page2).click());
    await settle();
    expect(s2.sent).toEqual([{ base: 'fixture', set: [{ key: 'owner.language', value: 'English' }] }]);
    expect(s2.asked).toEqual([{ kind: 'setUsageCeiling', name: 'home', window: 'seven_day', percent: 75 }]);
    expect([...page2.querySelectorAll('.said')].map((p) => p.textContent)).toEqual([
      // The fixture's engine says the same of every save it takes.
      'Saved: projects.wf-agents.slots = 4 instead of 3, and committed. The engine takes it as it starts again.',
      "Set home's weekly ceiling to 75%.",
    ]);
  });

  // The weekly ceiling is drawn on the bar of the week as a line at its share, and the bar says it on pointing; a
  // ceiling of another window, or none, draws no line. Fails where the line stands at another share, or the bar's words
  // leave the ceiling out.
  it('draws the weekly ceiling as a line on the bar of the week, and says it on pointing', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = {
      ...base,
      accounts: [
        { ...base.accounts[0], ceilings: [{ window: 'seven_day', percent: 90 }] },
        { ...base.accounts[1], ceilings: [{ window: 'five_hour', percent: 40 }] },
        base.accounts[2],
      ],
    };
    const page = draw(s.source, s.works);
    await settle();
    const rows = accountRows(page);
    const bar = cell(rows[0], 3).querySelector('[role="meter"]') as HTMLElement;
    const mark = bar.querySelector('.meter-mark') as HTMLElement;
    expect([mark.style.left, mark.style.transform]).toEqual(['90%', 'translateX(-90%)']);
    expect([bar.getAttribute('aria-label'), bar.title]).toEqual([
      "67% of the week's limit used; its ceiling is 90%",
      "67% of the week's limit used; its ceiling is 90%",
    ]);
    // The fill is the share used, as before.
    expect((bar.querySelector('.meter-fill') as HTMLElement).style.width).toBe('67%');
    expect(cell(rows[1], 3).querySelector('.meter-mark')).toBeNull();
    expect(cell(rows[1], 3).querySelector('[role="meter"]')?.getAttribute('aria-label')).toBe(
      "100% of the week's limit used",
    );
  });

  // An account at its limit, however the engine knows it, can be taken all the same, since a service may reset early or
  // be given more: its Use says until when and that taking it checks now whether it runs again, and its bar is red; an
  // account the service only warns of is at no limit. Fails where Use is off at a limit, where pressing it asks
  // nothing, where the warning is read as a limit, or a limit is not.
  it('takes an account at its limit with Use, saying until when and what taking it does, and reads no warning as a limit', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    const refused = week({ utilization: 1, allowed: false, refused: true, resets: base.now + 3 * HOUR });
    const warned = week({ utilization: 0.9, allowed: false, refused: false });
    s.accounts = {
      ...base,
      accounts: [
        base.accounts[0],
        { ...base.accounts[1], limited: { resets: base.now + 3 * HOUR }, usage: { ...quiet, windows: [refused] } },
        { ...base.accounts[2], limited: null, usage: { ...quiet, windows: [warned] } },
        { ...base.accounts[2], name: 'bare', limited: { resets: null }, usage: quiet },
        { ...base.accounts[2], name: 'only', limited: { resets: base.now + 5 * HOUR }, usage: quiet },
      ],
    };
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    const home = useOf(rows[1]);
    expect(home.disabled).toBe(false);
    expect(home.title).toMatch(/^At its limit until \d\d-\d\d \d\d:\d\d\. Take it to check now whether it runs again$/);
    const bar = cell(rows[1], 3).querySelector('[role="meter"]') as HTMLElement;
    expect(bar.classList.contains('meter-red')).toBe(true);
    expect(cell(rows[1], 3).textContent).toBe('100%');
    // The service warns of the third and refuses nothing: it is at no limit, and its share says it warns.
    expect(useOf(rows[2]).disabled).toBe(false);
    expect(useOf(rows[2]).title).toBe(
      "Run the agents under old from now on: each line's next round writes its session to old's cache",
    );
    expect(cell(rows[2], 3).querySelector('.warn-text')?.textContent).toBe('90%');
    expect(cell(rows[2], 3).querySelector('.meter-red')).toBeNull();
    expect(cell(rows[2], 3).title).toContain('seven_day 90%');
    expect(cell(rows[2], 3).title).toContain('warns');
    expect(cell(rows[2], 3).title).toContain('In the look of a warning');
    // A limit with no time said, and one where the service named no week at all: the limit alone, and its time as the
    // resets, with no bar of the week left.
    expect([useOf(rows[3]).disabled, useOf(rows[3]).title]).toEqual([
      false,
      'At its limit. Take it to check now whether it runs again',
    ]);
    expect(cell(rows[4], 3).textContent).toBe('at its limit');
    expect((cell(rows[4], 3).querySelector('[role="meter"]') as HTMLElement).classList.contains('meter-red')).toBe(true);
    expect(cell(rows[4], 5).textContent).toMatch(/^(5h 0m|4h 59m) \d\d-\d\d \d\d:\d\d$/);
    expect(cell(rows[4], 5).querySelector('[role="meter"]')).toBeNull();
    // Pressed, Use asks the engine to take the account at its limit.
    act(() => home.click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'take', name: 'home' }]);
    expect(page.querySelector('.said')?.textContent).toBe('The agents run under home.');
  });

  // An account whose week the items the page reads say runs out before it resets is marked beside its share, in the warning
  // colour; on pointing it says why, and no other row is marked. That an account the items say nothing of has no mark is
  // held by the test of the table above, whose cell of the week is the share and when it was read, and no more. Fails
  // where a row without an entry is marked or the mark has no words.
  it('marks the account whose week runs out before it resets beside its share, says why on pointing, and marks no other', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = base;
    const name = base.accounts[0].name;
    const runouts = [{ account: name, window: 'seven_day', usedPercent: 67, runsOut: base.now + 3 * DAY, resets: base.now + 4 * DAY }];
    const page = draw(s.source, s.works, runouts);
    await settle();
    const rows = accountRows(page);
    const mark = cell(rows[0], 3).querySelector('.warn-text') as HTMLElement;
    expect(mark.textContent).toBe(' runs out');
    expect(mark.title).toMatch(
      /^At the pace of this cycle the seven_day window, 67% used, is used up about \d{4}-\d\d-\d\d \d\d:\d\d:\d\d, before it resets at \d{4}-\d\d-\d\d \d\d:\d\d:\d\d\.$/,
    );
    expect([cell(rows[1], 3).textContent, cell(rows[2], 3).textContent].join(' ')).not.toContain('runs out');
  });

  // The items may still say a week runs out when the page's clock says it has reset, or that it was to run out by now, which
  // no reading has yet said otherwise of; no mark is drawn then. Fails where a mark outlives the reset or the time it gave.
  it.each([
    ['whose cycle has reset', -1000, DAY],
    ['that was to run out by now', DAY, -1000],
  ])('marks no account for a window %s, though the items still say it', async (_why, resetsIn, runsOutIn) => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = base;
    const runouts = [
      { account: base.accounts[0].name, window: 'seven_day', usedPercent: 67, runsOut: base.now + runsOutIn, resets: base.now + resetsIn },
    ];
    const page = draw(s.source, s.works, runouts);
    await settle();
    expect(cell(accountRows(page)[0], 3).textContent).toMatch(READ_SHARE('67%'));
  });

  it('says in words, never as an empty bar, what is known where the service named no week, and says a week that is not said and one that has reset', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    const failed = "The network does not reach the agents' service.";
    const row = (name: string, usage: AccountUsage): Row => ({ ...base.accounts[2], name, lasts: null, limited: null, usage });
    s.accounts = {
      ...withLogin(null, false),
      accounts: [
        base.accounts[0],
        row('looks', { ...quiet, looking: true }),
        row('failing', { ...quiet, failed }),
        row('silent', quiet),
        row('noshare', { ...quiet, windows: [week({ utilization: null })] }),
        row('past', { ...quiet, windows: [week({ resets: base.now - 60_000 })] }),
      ],
      inUse: 'work',
    };
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    expect(cell(rows[1], 3).textContent).toBe('looking');
    // A failed look is one word in the look of a failure, its why on pointing.
    expect(cell(rows[2], 3).textContent).toBe(' failed');
    expect(cell(rows[2], 3).querySelector('.failed')?.textContent).toBe(' failed');
    expect(cell(rows[2], 3).title).toBe(`The latest look under it failed: ${failed}`);
    // Where the program says nothing of the usage, the cell says so and not that none was seen.
    expect(cell(rows[3], 3).textContent).toBe('no usage reported');
    expect(cell(rows[4], 3).textContent).toBe('share not said');
    expect(cell(rows[4], 3).querySelector('[role="meter"]')).toBeNull();
    // A reset that has passed is said as one that has, with no bar of what is left.
    expect(cell(rows[5], 5).textContent).toMatch(/^reset \d\d-\d\d \d\d:\d\d$/);
    expect(cell(rows[5], 5).querySelector('[role="meter"]')).toBeNull();
    expect(cell(rows[5], 3).textContent).toBe('50%');
  });

  it('counts down to a reset while the view stays open', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    try {
      const s = settingsSource();
      const accounts = fixtureAccounts();
      const old = accounts.accounts[2];
      const windows = [week({ utilization: 0.1, resets: accounts.now + 90 * 60_000 })];
      accounts.accounts[2] = { ...old, usage: { ...quiet, windows } };
      s.accounts = accounts;
      const page = draw(s.source);
      await settle();
      const resets = cell(accountRows(page)[2], 5);
      expect(resets.querySelector('.num')?.textContent).toBe('1h 30m');
      const fill = () => (resets.querySelector('.meter-fill') as HTMLElement).style.width;
      const before = fill();
      act(() => vi.advanceTimersByTime(10 * 60_000));
      expect(resets.querySelector('.num')?.textContent).toBe('1h 20m');
      expect(Number.parseFloat(fill())).toBeLessThan(Number.parseFloat(before));
    } finally {
      vi.useRealTimers();
    }
  });

  // A window with a ceiling keeps the engine's reading only until the time the engine says it holds: from then its
  // share is not said, and its ceiling still stands in its box. Fails where a reading past that time is shown, or the
  // ceiling goes with it.
  it('stops showing a capped reading at the deadline kept by the engine, and keeps the ceiling in view', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    try {
      const s = settingsSource();
      const account = s.accounts.accounts[0];
      account.usage.windows = [week({ utilization: 0.5, resets: s.accounts.now + 10_000 })];
      account.ceilings = [{ window: 'seven_day', percent: 90, readingValidUntil: s.accounts.now + 11_000 }];
      const page = draw(s.source);
      await settle();
      const row = accountRows(page)[0];
      act(() => vi.advanceTimersByTime(10_000));
      // The time the reading was taken is shown after the share, so the share is read from its own element.
      expect(cell(row, 3).querySelector('.num')?.textContent).toBe('50%');
      expect(cell(row, 3).querySelector('.meter-mark')).not.toBeNull();
      act(() => vi.advanceTimersByTime(1_000));
      expect(cell(row, 3).querySelector('.num')).toBeNull();
      expect(cell(row, 3).textContent).toContain('share not said');
      expect(box(page, 'work weekly ceiling in percent').value).toBe('90');
    } finally {
      vi.useRealTimers();
    }
  });

  it('takes an account at once with Use and asks once, in its own row, before removing one', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const use = useOf(accountRows(page)[2]);
    expect(use.title).toBe(
      "Run the agents under old from now on: each line's next round writes its session to old's cache",
    );
    act(() => use.click());
    await settle();
    // No question is asked: the act is sent as it is pressed.
    expect(s.asked).toEqual([{ kind: 'take', name: 'old' }]);
    expect(page.querySelector('.said')?.textContent).toBe('The agents run under old.');
    act(() => button(accountRows(page)[2], 'Remove').click());
    const ask = accountRows(page)[2].querySelector('.ask-line') as HTMLElement;
    expect(ask.textContent).toBe('Remove? Remove Cancel');
    expect(button(ask, 'Remove').title).toBe('Remove old and delete its token from the keychain');
    act(() => button(accountRows(page)[2], 'Cancel').click());
    expect(accountRows(page)[2].querySelector('.ask-line')).toBeNull();
    expect(s.asked).toHaveLength(1);
    act(() => button(accountRows(page)[2], 'Remove').click());
    // The row says Remove twice now: the question's own, which acts.
    act(() => button(accountRows(page)[2].querySelector('.ask-line')!, 'Remove').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'remove', name: 'old' });
    expect(page.querySelector('.said')?.textContent).toBe('Removed old.');
  });

  // Codex's usage windows are a ChatGPT plan's: an account of a login has them read, and one of an API key has none to
  // read. Fails where an API key is said not to be seen yet, a login is said to report no usage, or a read that failed
  // is left out of the row.
  it('says of a Codex account of a login that its usage is read and why a read failed, and of one of an API key that it has no windows', async () => {
    const s = settingsSource();
    const base = withCodex();
    const row = (name: string, login: boolean, usage: AccountUsage): Row => ({
      ...base.accounts[2],
      name,
      program: 'codex',
      login,
      lasts: null,
      limited: null,
      usage,
    });
    const why = 'the app-server gave no answer';
    s.accounts = {
      ...base,
      accounts: [
        base.accounts[0],
        row('key', false, quiet),
        row('plan', true, quiet),
        row('broken', true, { ...quiet, notRead: why }),
      ],
      inUse: 'work',
    };
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    expect(cell(rows[1], 3).textContent).toBe('no usage reported');
    expect(cell(rows[2], 3).textContent).toBe('not seen');
    expect(cell(rows[3], 3).textContent).toBe('not seen failed');
    expect(cell(rows[3], 3).querySelector('.failed')?.textContent).toBe(' failed');
    expect(cell(rows[3], 3).title).toBe(`The latest look under it failed: ${why}`);
  });

  it('says of an account of a login that it is one and what it costs, and gives the command to sign it in again where its look found the program could not run', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const failed = 'Your access token could not be refreshed. Please log out and sign in again.';
    const offline = "The network does not reach the agents' service.";
    const login = (name: string, usage = quiet) => ({ ...base.accounts[2], name, login: true, lasts: null, limited: null, usage });
    s.accounts = {
      ...withLogin(command, false),
      accounts: [
        base.accounts[0],
        login('plan'),
        login('lapsed', { ...quiet, failed, cannotRun: true }),
        login('away', { ...quiet, failed: offline }),
      ],
      inUse: 'work',
    };
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    // A token's row is as it was: no mark of a login, and its end on pointing.
    expect(cell(rows[0], 1).textContent).toBe('work');
    expect(cell(rows[0], 1).title).toMatch(/its token lasts until/);
    // A login's row says it is one, and on pointing what it costs; it has no end of its own to warn of.
    expect(cell(rows[1], 1).textContent).toBe('plan · login');
    expect(cell(rows[1], 1).title).toContain('counted at API prices');
    expect(cell(rows[1], 1).title).not.toContain('its token lasts');
    expect(cell(rows[1], 1).querySelector('.warn-text')).toBeNull();
    expect(cell(rows[1], 3).textContent).toBe('no usage reported');
    // The command is given under the table, for the name of the account whose look failed so, once: not for a look that
    // failed for a network that is down, which signing in again mends not.
    const again = [...page.querySelectorAll('p.small')].filter((p) => p.textContent?.startsWith('Sign '));
    expect(again.map((p) => p.textContent)).toEqual([
      'Sign lapsed in again: mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    ]);
    expect(again[0].querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    );
    expect(cell(rows[3], 3).title).toContain(offline);
    // Removing one says what goes with it.
    act(() => button(rows[1] as HTMLElement, 'Remove').click());
    expect(button(accountRows(page)[1], 'Remove').title).toBe(
      'Remove plan and delete its login directory, which keeps the sign-in; its sessions stay',
    );
  });

  // The way back in is for a login: a token whose look failed is mended by a new token, not by signing in, and a page
  // whose program has no login command has none to give.
  it('gives the sign-in command only for a login, and none where the program has no login command', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const failed: AccountUsage = { ...quiet, failed: 'API Error: 401 Unauthorized', cannotRun: true };
    const row = (name: string, login: boolean) => ({ ...base.accounts[2], name, login, lasts: null, limited: null, usage: failed });
    s.accounts = { ...withLogin(null), accounts: [row('key', false), row('plan', true)], inUse: 'key' };
    const page = draw(s.source);
    await settle();
    expect(page.textContent).not.toContain('in again');
    s.accounts = { ...withLogin(command), accounts: s.accounts.accounts, inUse: 'key' };
    const again = draw(s.source);
    await settle();
    const said = [...again.querySelectorAll('p.small')].map((p) => p.textContent).filter((t) => t?.startsWith('Sign '));
    expect(said).toEqual(['Sign plan in again: mkdir -p /data/logins/plan && CODEX_HOME=/data/logins/plan codex login']);
  });

  it('adds an account in a row of the table: says it is checking the token, then what came of it, and keeps the name typed but never the token', async () => {
    const s = settingsSource();
    const held: { answer?: (done: AccountDone) => void } = {};
    s.answer = () => new Promise((resolve) => (held.answer = resolve));
    const page = draw(s.source);
    await settle();
    expect(page.querySelector('.account-form')).toBeNull();
    act(() => button(page, 'Add account').click());
    const form = page.querySelector('.account-form') as HTMLElement;
    expect(form.parentElement?.parentElement?.getAttribute('aria-label')).toBe('The accounts');
    expect(button(page, 'Add account').disabled).toBe(true);
    // The program is picked even where one is offered, and the words under the form are the picked program's.
    const pick = form.querySelector('select#account-program') as HTMLSelectElement;
    expect([...pick.options].map((o) => o.value)).toEqual(['claude']);
    expect(page.querySelector('.account-words')?.textContent).toBe(
      'Run claude setup-token while the browser is signed in to that account, and paste the token it prints.',
    );
    expect(page.querySelector('.account-words code.mono')?.textContent).toBe('claude setup-token');
    const add = () => button(form, 'Add');
    expect(add().disabled).toBe(true);
    type(accountBox(page, 'name'), 'max');
    expect(add().title).toBe("Paste the account's token");
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(accountBox(page, 'token').type).toBe('password');
    expect(storedText()).toContain('max');
    expect(storedText()).not.toContain('sk-ant');
    act(() => add().click());
    expect(s.asked).toEqual([{ kind: 'add', program: 'claude', name: 'max', token: 'sk-ant-oat01-secret' }]);
    expect(page.querySelector('[role="status"]')?.textContent).toBe('Checking the token: this may take up to two minutes.');
    expect(add().disabled).toBe(true);
    await act(async () => held.answer?.({ atLimit: true, resets: Date.UTC(2026, 10, 19, 15), notLetGo: null }));
    await settle();
    expect(page.querySelector('.said')?.textContent).toMatch(
      /^Added max: its token is at its usage limit, which resets in (3h 0m|2h 59m) \(\d\d-\d\d \d\d:\d\d\)\.$/,
    );
    // The form is closed, and neither the name nor the token is kept.
    expect(page.querySelector('.account-form')).toBeNull();
    expect(storedText()).not.toContain('settings-account-draft');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('opens the form where a name was typed and not sent, and Cancel closes it and forgets the name', async () => {
    localStorage.setItem('settings-account-draft', 'kept');
    const page = draw(settingsSource().source);
    await settle();
    expect(accountBox(page, 'name').value).toBe('kept');
    act(() => button(page, 'Cancel').click());
    expect(page.querySelector('.account-form')).toBeNull();
    expect(storedText()).not.toContain('kept');
    expect(button(page, 'Add account').disabled).toBe(false);
  });

  it("says the engine's words where a token is refused or could not be checked, and a name that is no name or is taken", async () => {
    const s = settingsSource();
    s.answer = async () => {
      throw new Error('No account was added: the service refused the token: Invalid bearer token.');
    };
    const page = draw(s.source);
    await settle();
    act(() => button(page, 'Add account').click());
    const add = () => button(page.querySelector('.account-form')!, 'Add');
    type(accountBox(page, 'name'), 'Max!');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(add().title).toBe('A name is small letters, digits and dashes, beginning with a letter or a digit');
    type(accountBox(page, 'name'), 'home');
    expect(add().title).toBe('An account named home is added already');
    type(accountBox(page, 'name'), 'max');
    act(() => add().click());
    await settle();
    expect(page.querySelector('[role="alert"]')?.textContent).toBe(
      'Refused: No account was added: the service refused the token: Invalid bearer token.',
    );
    // The form stays, with the name typed, to be sent again.
    expect(accountBox(page, 'name').value).toBe('max');
    s.answer = async () => {
      throw new Error('No account was added: the token could not be checked, so it was not kept: offline; add it again.');
    };
    act(() => add().click());
    await settle();
    expect(page.querySelector('[role="alert"]')?.textContent).toContain('could not be checked');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('offers a login only where the program has one: the command with the name typed in it, and the account added by it', async () => {
    const plain = draw(settingsSource().source);
    await settle();
    act(() => button(plain, 'Add account').click());
    expect(buttons(plain)).not.toContain('Add login');
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    s.accounts = withLogin(command);
    const page = draw(s.source);
    await settle();
    act(() => button(page, 'Add account').click());
    const login = page.querySelector('.account-login-line') as HTMLElement;
    // Until the name typed is a name, the command says where it goes; then the command is the one to copy.
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/<name> && CODEX_HOME=/data/logins/<name> codex login',
    );
    const add = () => button(login, 'Add login');
    expect(add().disabled).toBe(true);
    type(accountBox(page, 'name'), 'Plan!');
    expect(add().title).toBe('A name is small letters, digits and dashes, beginning with a letter or a digit');
    expect(login.querySelector('code.mono')?.textContent).toContain('<name>');
    type(accountBox(page, 'name'), 'home');
    expect(add().title).toBe('An account named home is added already');
    type(accountBox(page, 'name'), 'plan');
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/plan && CODEX_HOME=/data/logins/plan codex login',
    );
    expect(add().disabled).toBe(false);
    act(() => add().click());
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'claude', name: 'plan' }]);
    expect(page.querySelector('[role="status"]')?.textContent).toBe('Checking the login: this may take up to two minutes.');
    await settle();
    expect(page.querySelector('.said')?.textContent).toBe('Added plan.');
    expect(page.querySelector('.account-form')).toBeNull();
  });

  // The owner pastes a token in the box beside the form of a login, and presses Add login: the engine is asked for a
  // login alone, and no token is sent or kept anywhere. A login refused leaves the name typed, for the owner to sign in
  // and press again.
  it('asks for a login with no token, though one is typed beside it, and keeps the name where the login is refused', async () => {
    const s = settingsSource();
    s.accounts = withLogin('mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login');
    s.answer = async () => {
      throw new Error('No account was added: the login was refused: /data/logins/plan holds no sign-in (auth.json).');
    };
    const page = draw(s.source);
    await settle();
    act(() => button(page, 'Add account').click());
    type(accountBox(page, 'name'), 'plan');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    act(() => button(page.querySelector('.account-login-line')!, 'Add login').click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'claude', name: 'plan' }]);
    expect(JSON.stringify(s.asked)).not.toContain('sk-ant');
    expect(storedText()).not.toContain('sk-ant');
    expect(accountBox(page, 'name').value).toBe('plan');
    expect(page.querySelector('[role="alert"]')?.textContent).toContain('holds no sign-in (auth.json)');
  });

  // The program an account is added for is picked in the form, which starts at the program of the account in use: the
  // words under the form, the login command and the button follow the pick, what is asked names it, and every account,
  // of whichever program, has Use. Fails where the account is added for the program of the account in use whatever is
  // picked, the words stay those of that program, or an account of another program has no Use.
  it('adds an account for the program picked, and offers Use on the account of the other program too', async () => {
    const s = settingsSource();
    s.accounts = withCodex();
    const page = draw(s.source);
    await settle();
    act(() => button(page, 'Add account').click());
    const pick = page.querySelector('select#account-program') as HTMLSelectElement;
    expect([...pick.options].map((o) => o.value)).toEqual(['claude', 'codex']);
    expect(pick.value).toBe('claude');
    expect(buttons(page)).not.toContain('Add login');
    expect(page.querySelector('.account-words')?.textContent).toContain('claude setup-token');
    type(pick, 'codex');
    expect(pick.value).toBe('codex');
    expect(page.querySelector('.account-words')?.textContent).toBe('Paste an OpenAI API key.');
    type(accountBox(page, 'name'), 'second');
    expect(page.querySelector('.account-login-line code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/second && CODEX_HOME=/data/logins/second codex login',
    );
    act(() => button(page.querySelector('.account-login-line')!, 'Add login').click());
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'codex', name: 'second' }]);
    await settle();
    act(() => button(page, 'Add account').click());
    type(accountBox(page, 'name'), 'key');
    type(accountBox(page, 'token'), 'sk-proj-secret');
    expect((page.querySelector('select#account-program') as HTMLSelectElement).value).toBe('codex');
    act(() => button(page.querySelector('.account-form')!, 'Add').click());
    expect(s.asked[1]).toEqual({ kind: 'add', program: 'codex', name: 'key', token: 'sk-proj-secret' });
    await settle();
    // The rows say their program, and each has Use, whichever program it is of.
    const rows = accountRows(page);
    expect(cell(rows[0], 2).textContent).toBe('claude');
    expect(cell(rows[0], 2).title).toBe('Added for claude.');
    expect(cell(rows[3], 1).textContent).toBe('spare · login');
    expect(cell(rows[3], 2).textContent).toBe('codex');
    expect(cell(rows[3], 2).title).toBe('Added for codex.');
    expect(buttons(rows[3] as HTMLElement)).toEqual(['Use', 'On', 'Off', 'Remove']);
    expect(useOf(rows[3]).disabled).toBe(false);
  });

  it('says in one line that no round runs while no account is in use, and why none can be added where none can', async () => {
    const s = settingsSource();
    const missing = '/usr/bin/security is not on this system, and no token can be kept in the login keychain';
    s.accounts = { ...fixtureAccounts(), accounts: [], inUse: null, closed: missing };
    const page = draw(s.source);
    await settle();
    expect(accountRows(page)).toEqual([]);
    expect(page.textContent).toContain("No account is in use, and no agent's round runs until one is.");
    act(() => button(page, 'Add account').click());
    type(accountBox(page, 'name'), 'max');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    const add = button(page.querySelector('.account-form')!, 'Add');
    expect(add.disabled).toBe(true);
    expect(add.title).toBe(missing);
    expect(page.textContent).toContain(`No account can be added or taken, and no agent runs: ${missing}`);
  });

  it("says in the look of a failure that a removed account's token is still kept", async () => {
    const s = settingsSource();
    s.answer = async () => ({ atLimit: false, resets: null, notLetGo: 'old: User interaction is not allowed.' });
    const page = draw(s.source);
    await settle();
    act(() => button(accountRows(page)[2], 'Remove').click());
    act(() => button(accountRows(page)[2].querySelector('.ask-line')!, 'Remove').click());
    await settle();
    const said = page.querySelector('[role="alert"]');
    expect(said?.className).toBe('failed');
    expect(said?.textContent).toBe(
      'Removed old, but a token is still in the keychain, and is let go of again at the next removal and as the ' +
        'engine starts: old: User interaction is not allowed.',
    );
  });

  // A login whose directory is in use by a round is removed all the same and its sign-in let go of later: the words say
  // its sign-in, not a token or the keychain, which the account never had.
  it("says of a login removed while a round runs in it that its sign-in stays in its directory, with the engine's words", async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = {
      ...base,
      accounts: [base.accounts[0], { ...base.accounts[2], name: 'plan', login: true, lasts: null }],
    };
    s.answer = async () => ({
      atLimit: false,
      resets: null,
      notLetGo: 'plan: the login directory of plan is in use by a round',
    });
    const page = draw(s.source);
    await settle();
    act(() => button(accountRows(page)[1], 'Remove').click());
    act(() => button(accountRows(page)[1].querySelector('.ask-line')!, 'Remove').click());
    await settle();
    const said = page.querySelector('[role="alert"]')?.textContent ?? '';
    expect(said).toContain('Removed plan, but its sign-in is still in its login directory');
    expect(said).toContain('the login directory of plan is in use by a round');
    expect(said).not.toContain('keychain');
  });

  it('looks under the accounts as it opens, reads them again on a change, and says where a look was refused', async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    expect(s.looks).toBe(1);
    // The looks come back: the engine says the accounts changed, and the view reads them again; a change of the works
    // alone reads nothing.
    const reads = s.accountReads;
    const accounts = fixtureAccounts();
    accounts.accounts[2] = { ...accounts.accounts[2], usage: { ...quiet, windows: [week({ utilization: 0.25 })] } };
    s.accounts = accounts;
    act(() => s.changed({ works: [1], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(s.accountReads).toBe(reads);
    act(() => s.changed(changedAccounts));
    await settle();
    // Two parts of the view read the accounts, the view itself (for the Accounts section and the ceilings typed in its
    // draft) and the Levels section (which program is in use, and which has no account), and each reads them once as
    // the engine says they changed.
    expect(s.accountReads).toBe(reads + 2);
    expect(cell(accountRows(page)[2], 3).textContent).toBe('25%');
    expect(s.looks, 'looked once, as it opened').toBe(1);
    const refused = settingsSource();
    refused.source.look = async () => {
      throw new Error('The engine has stopped.');
    };
    const again = draw(refused.source);
    await settle();
    expect(again.querySelector('[role="alert"]')?.textContent).toBe('The usage was not looked at: The engine has stopped.');
  });

  // Each account has a switch that says whether the engine may take it at a usage limit: On as the engine holds it, saved as
  // it is pressed, and what a choice does is said on pointing, with, while the engine is to move to no account, that
  // the mark takes effect once it is. Fails where an account that is closed shows On, where pressing the choice already
  // taken asks the engine anything, where the act names another account or another mark, where the answer is not read
  // back, or where the words on pointing leave out that the engine moves nowhere while the switch for it is Off.
  it('has a switch in each row that says whether the engine may take the account at a usage limit, saved as it is pressed', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = { ...base, accounts: [base.accounts[0], { ...base.accounts[1], openToMoves: false }, base.accounts[2]] };
    const page = draw(s.source, s.works);
    await settle();
    const head = [...page.querySelectorAll('table[aria-label="The accounts"] thead th')].find((h) => h.textContent === 'Open to moves');
    expect(head?.getAttribute('title')).toBe(
      'Whether the engine may take the account when the account in use is at its usage limit',
    );
    const mark = (n: number) => {
      const row = accountRows(page)[n];
      const pressed = (text: string) => button(row, text).getAttribute('aria-pressed');
      return [pressed('On'), pressed('Off')];
    };
    expect([mark(0), mark(1), mark(2)]).toEqual([['true', 'false'], ['false', 'true'], ['true', 'false']]);
    const row = (n: number) => accountRows(page)[n];
    // The engine moves to no account while the switch for it is Off: what each choice does is said, with that.
    expect(button(row(0), 'On').title).toBe(
      'The engine may take work at a usage limit. The engine moves to no account while Move on at the limit is Off, so this takes effect once it is On.',
    );
    expect(button(row(1), 'Off').title).toMatch(
      /^The engine takes home at no usage limit; you may still take it, and items pinned to it still run under it\. The engine moves to no account/,
    );
    // Pressing the choice already taken asks nothing; the other choice is asked for, by the account's name.
    act(() => button(row(1), 'Off').click());
    expect(s.asked).toEqual([]);
    act(() => button(row(1), 'On').click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'setOpenToMoves', name: 'home', open: true }]);
    expect(page.querySelector('.said')?.textContent).toBe('The engine may take home at a usage limit.');
    act(() => button(row(0), 'Off').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'setOpenToMoves', name: 'work', open: false });
    expect(page.querySelector('.said')?.textContent).toBe('The engine takes work at no usage limit.');
    // What the engine answers is what the switch shows: the accounts are read again, with the engine's own marks.
    s.accounts = {
      ...base,
      movingOn: true,
      accounts: [{ ...base.accounts[0], openToMoves: false }, base.accounts[1], base.accounts[2]],
    };
    act(() => s.changed(changedAccounts));
    await settle();
    expect([mark(0), mark(1)]).toEqual([['false', 'true'], ['true', 'false']]);
    // With the engine to move, a choice says what it does and no more.
    expect(button(row(0), 'On').title).toBe('The engine may take work at a usage limit');
  });

  describe('the accounts taken in the last seven days', () => {
    const hour = HOUR;
    const moves = (now: number): AccountMove[] => [
      { at: now - 60_000, from: 'work', to: 'home', by: 'owner', leftResets: null },
      { at: now - 9 * hour, from: 'home', to: 'work', by: 'engine', leftResets: now + 2 * DAY },
      {
        at: now - 18 * hour, from: 'work', to: 'home', by: 'engine', leftResets: now + DAY,
        leftCeiling: { window: 'seven_day', percent: '90' },
      },
      { at: now - 30 * hour, from: 'old', to: 'home', by: 'engine', leftResets: null },
      { at: now - 50 * hour, from: null, to: 'old', by: 'owner', leftResets: null },
    ];

    it('is a line folded, with how many there are, and opened, a table of when, from and to, and why', async () => {
      const s = settingsSource();
      const accounts = fixtureAccounts();
      s.accounts = { ...accounts, moves: moves(accounts.now) };
      const page = draw(s.source, s.works);
      await settle();
      const fold = page.querySelector('.moves-line button.fold') as HTMLElement;
      expect(fold.textContent).toBe('Moves in the last 7 days (5)');
      expect(fold.getAttribute('aria-expanded')).toBe('false');
      // The arrow is drawn: no character of it is in the text, and it is hidden from a reader of the page.
      const caret = fold.querySelector('.caret') as HTMLElement;
      expect([caret.textContent, caret.getAttribute('aria-hidden')]).toEqual(['', 'true']);
      expect(page.querySelector('table[aria-label="The accounts taken in the last 7 days"]')).toBeNull();
      act(() => fold.click());
      expect(fold.getAttribute('aria-expanded')).toBe('true');
      const table = page.querySelector('table[aria-label="The accounts taken in the last 7 days"]') as HTMLElement;
      expect([...table.querySelectorAll('thead th')].map((h) => h.textContent)).toEqual(['At', 'From → to', 'Why']);
      const cells = [...table.querySelectorAll('tbody tr')].map((tr) => [...tr.children].map((td) => td.textContent));
      expect(cells).toHaveLength(5);
      // The owner's take is by hand; the engine's, that the account it left was at its limit, with when it is usable
      // again where that was said.
      expect(cells[0].slice(1)).toEqual(['work → home', 'by hand']);
      expect(cells[1].slice(1)).toEqual([
        'home → work',
        expect.stringMatching(/^home at its limit, usable again \d\d-\d\d \d\d:\d\d$/),
      ]);
      expect(cells[2].slice(1)).toEqual([
        'work → home',
        expect.stringMatching(/^work reached its 90% weekly ceiling, held until \d\d-\d\d \d\d:\d\d$/),
      ]);
      expect(cells[3].slice(1)).toEqual(['old → home', 'old at its limit']);
      expect(cells[4].slice(1)).toEqual(['no account → old', 'by hand']);
      expect(cells[0][0]).toMatch(/^\d\d-\d\d \d\d:\d\d$/);
      act(() => fold.click());
      expect(page.querySelector('table[aria-label="The accounts taken in the last 7 days"]')).toBeNull();
    });

    it('says, opened, that none was taken, where none was', async () => {
      const page = draw(settingsSource().source);
      await settle();
      const fold = page.querySelector('.moves-line button.fold') as HTMLElement;
      expect(fold.textContent).toBe('Moves in the last 7 days (0)');
      act(() => fold.click());
      expect(page.textContent).toContain('No account was taken in the last 7 days.');
    });

    it('stands beside the switch that lets the engine move to another account at a limit, off until the owner switches it', async () => {
      const s = settingsSource();
      const page = draw(s.source, s.works);
      await settle();
      const line = page.querySelector('.moves-line') as HTMLElement;
      expect(line.textContent).toContain('Move on at the limit');
      const choice = (text: string) => button(line, text);
      expect(choice('Off').getAttribute('aria-pressed')).toBe('true');
      expect(choice('On').getAttribute('aria-pressed')).toBe('false');
      expect(choice('On').title).toMatch(/^When the account in use is at its usage limit, the engine checks the other accounts/);
      // Pressing the choice already pressed asks nothing.
      act(() => choice('Off').click());
      expect(s.asked).toEqual([]);
      act(() => choice('On').click());
      await settle();
      expect(s.asked).toEqual([{ kind: 'setMovingOn', on: true }]);
      expect(page.querySelector('.said')?.textContent).toBe('The engine moves to another account at a usage limit.');
      // The engine's answer is what the switch shows: it is read again after the act.
      s.accounts = { ...fixtureAccounts(), movingOn: true };
      act(() => s.changed(changedAccounts));
      await settle();
      expect(page.querySelector('.moves-line [aria-pressed="true"]')?.textContent).toBe('On');
      act(() => button(page.querySelector('.moves-line')!, 'Off').click());
      await settle();
      expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'setMovingOn', on: false });
    });
  });
});
