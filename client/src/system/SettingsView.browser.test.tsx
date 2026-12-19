// The Settings view in a real browser (Chromium), where the page's styles apply and layout is the browser's own: the
// command that signs an account of a login in holds the path of the data directory twice, and keeps inside the window
// however long that path is, its button beside it; and the keys of a program that reports no cost keep inside a narrow
// window. A stand-in for the browser has no layout, so only here can what runs past the window's edge be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';
import '../styles/settings.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { type Source, SourceContext, sourceOf } from '../works/source';
import { type SystemSource, SystemSourceContext } from './api';
import { fixtureAccounts, fixtureSettings, fixtureSystem } from './fixtures';
import type { AccountsPage, SettingsPage } from './api';
import { SettingsView } from './SettingsView';
import { OTHER } from './settings/ProgramLevels';

let host: HTMLDivElement | undefined;
let root: Root | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
});

/// The accounts of the fixture, whose program signs a login in by this command.
function withLogin(login: string): AccountsPage {
  const base = fixtureAccounts();
  return { ...base, programs: [{ ...base.programs[0], login }] };
}

/// The Settings view in a host this wide, over accounts whose program signs a login in by this command, and settings as
/// the file gives them, with the form that adds an account open where `open`.
async function drawn(
  width: number,
  login: string,
  settings: SettingsPage = fixtureSettings(),
  accounts: AccountsPage = withLogin(login),
  open = true,
): Promise<HTMLElement> {
  const source: SystemSource = {
    loadSystem: async (weeks) => fixtureSystem(weeks),
    loadUnderWay: async () => [],
    loadWorksSpent: async () => null,
    loadSettings: async () => settings,
    saveSettings: async () => ({ said: '', committed: false }),
    restart: async () => undefined,
    loadAccounts: async () => accounts,
    account: async () => ({ atLimit: false, resets: null, notLetGo: null }),
    look: async () => ({ looking: [] }),
  };
  const works: Source = {
    ...sourceOf(''),
    changes: () => () => undefined,
    loadEngine: async () => ({
      slots: [],
      scope: { open: [], whole: true },
      keepWarm: true,
      architectAnswers: false,
    }),
  };
  host = document.createElement('div');
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  root.render(
    <SourceContext.Provider value={works}>
      <SystemSourceContext.Provider value={source}>
        <SettingsView />
      </SystemSourceContext.Provider>
    </SourceContext.Provider>,
  );
  await expect.poll(() => host!.querySelectorAll('table[aria-label="The accounts"] tbody tr').length, { interval: 5 }).toBeGreaterThan(0);
  if (open) {
    [...host.querySelectorAll('button')].find((b) => b.textContent === 'Add account')!.click();
    await expect.poll(() => host!.querySelectorAll('.account-form').length, { interval: 5 }).toBe(1);
  }
  return host;
}

describe('the accounts of the Settings view', () => {
  it('shows when the displayed usage was read beside its weekly share', async () => {
    const accounts = fixtureAccounts();
    const readAt = accounts.now - 3 * 60 * 60 * 1000;
    const [work, home, old] = accounts.accounts;
    const usage = { ...work.usage, readAt };
    const page = await drawn(1280, '', fixtureSettings(), {
      ...accounts,
      accounts: [{ ...work, usage }, home, old],
    }, false);
    const table = page.querySelector('table[aria-label="The accounts"]')!;
    const used = table.querySelector('[role="meter"][aria-label="67% of the week\'s limit used"]')!.closest('td')!;
    const read = used.querySelector('time');
    expect(read?.dateTime, 'the weekly share shows the time of its reading').toBe(new Date(readAt).toISOString());
    expect(read?.textContent?.trim()).toBeTruthy();
    expect(table.querySelector('tbody tr:last-child time')).toBeNull();
  });

  it('keeps the command that signs a login in inside a narrow window, with its button beside it, however long the path', async () => {
    // A data directory whose path is one long word, which a command that names it twice cannot break at a space.
    const path = `/Users/someone/${'a-directory-with-a-long-name/'.repeat(5)}wf-agents-data/logins/{name}`;
    const page = await drawn(420, `mkdir -p ${path} && CODEX_HOME=${path} codex login`);
    const login = page.querySelector<HTMLElement>('.account-login-line')!;
    const room = page.getBoundingClientRect();
    const says = login.querySelector<HTMLElement>('.account-login')!;
    const box = says.getBoundingClientRect();
    expect(box.left, 'the command begins inside the window').toBeGreaterThanOrEqual(room.left);
    expect(box.right, 'the command ends inside the window').toBeLessThanOrEqual(room.right);
    expect(says.scrollWidth, 'the command is cut at its edge').toBeLessThanOrEqual(says.clientWidth);
    const button = [...login.querySelectorAll('button')].find((b) => b.textContent === 'Add login')!;
    expect(button.getBoundingClientRect().right, 'the button stays inside the window').toBeLessThanOrEqual(room.right);
    expect(page.scrollWidth, 'the window does not scroll sideways for it').toBeLessThanOrEqual(page.clientWidth);
  });
});

describe('the accounts at the widths of the window', () => {
  /// The accounts of the fixture with the moves of a week, one the owner's and two the engine's.
  function withMoves(): AccountsPage {
    const base = fixtureAccounts();
    const hour = 3_600_000;
    return {
      ...base,
      movingOn: true,
      moves: [
        { at: base.now - hour, from: 'home', to: 'work', by: 'owner', leftResets: null },
        { at: base.now - 30 * hour, from: 'old', to: 'home', by: 'engine', leftResets: base.now + 5 * hour },
        { at: base.now - 90 * hour, from: 'work', to: 'old', by: 'engine', leftResets: null },
      ],
    };
  }

  for (const width of [1280, 1512, 1920]) {
    it(`keeps inside a window ${width} pixels wide, each cell on one line, and draws the bars to their share`, async () => {
      const page = await drawn(width, '', fixtureSettings(), withMoves(), false);
      const table = page.querySelector<HTMLElement>('table[aria-label="The accounts"]')!;
      const room = page.getBoundingClientRect();
      expect(page.scrollWidth, 'the window does not scroll sideways').toBeLessThanOrEqual(page.clientWidth);
      expect(table.getBoundingClientRect().right, 'the table ends inside the window').toBeLessThanOrEqual(room.right);
      // Every cell is on one line, cut at its edge: a line the height of a control, not of two.
      for (const cell of table.querySelectorAll<HTMLElement>('tbody td')) {
        expect(getComputedStyle(cell).whiteSpace, `${cell.textContent} stays on one line`).toBe('nowrap');
        expect(cell.getBoundingClientRect().height, `${cell.textContent} is one line high`).toBeLessThan(40);
      }
      // The button in the first column is as wide as its cell, so that "In use" and "Use" are one size.
      const buttons = [...table.querySelectorAll<HTMLElement>('tbody td:first-child button')];
      expect(buttons.map((b) => b.textContent)).toEqual(['In use', 'Use', 'Use']);
      expect(new Set(buttons.map((b) => Math.round(b.getBoundingClientRect().width))).size).toBe(1);
      // A bar's fill is its share of the track: the week used 67%, and 4 of 7 days left.
      const fills = [...table.querySelectorAll<HTMLElement>('tbody tr:first-child [role="meter"]')].map((bar) => {
        const track = bar.getBoundingClientRect().width;
        return bar.querySelector<HTMLElement>('.meter-fill')!.getBoundingClientRect().width / track;
      });
      expect(fills).toHaveLength(2);
      expect(fills[0]).toBeCloseTo(0.67, 1);
      expect(fills[1]).toBeCloseTo(4 / 7, 1);
      // The time each weekly share was read at is beside it, on its cell's one line and inside the table: one for each
      // account whose usage the service named, none for the account of which nothing is known.
      const reads = [...table.querySelectorAll<HTMLElement>('tbody td time')];
      expect(reads, 'a time for each of the two rows that have a reading').toHaveLength(2);
      for (const read of reads) {
        expect(read.getBoundingClientRect().right, 'the time ends inside its cell').toBeLessThanOrEqual(
          read.closest('td')!.getBoundingClientRect().right,
        );
      }
    });
  }

  it('turns the arrow of the fold where it opens, and shows the moves in a table that stays inside the window', async () => {
    const page = await drawn(1280, '', fixtureSettings(), withMoves(), false);
    const fold = page.querySelector<HTMLButtonElement>('.moves-line button.fold')!;
    const caret = fold.querySelector<HTMLElement>('.caret')!;
    expect(fold.textContent).toBe('Moves in the last 7 days (3)');
    expect(getComputedStyle(caret).transform).toBe('none');
    fold.click();
    await expect.poll(() => getComputedStyle(caret).transform, { interval: 5 }).not.toBe('none');
    const table = page.querySelector<HTMLElement>('table[aria-label="The accounts taken in the last 7 days"]')!;
    expect(table.querySelectorAll('tbody tr')).toHaveLength(3);
    expect(table.getBoundingClientRect().right).toBeLessThanOrEqual(page.getBoundingClientRect().right);
    for (const cell of table.querySelectorAll<HTMLElement>('tbody td')) {
      expect(cell.getBoundingClientRect().height, `${cell.textContent} is one line high`).toBeLessThan(40);
    }
    expect(page.scrollWidth).toBeLessThanOrEqual(page.clientWidth);
  });
});

describe('the program an account is added for', () => {
  it('is picked beside the name, inside a narrow window, and the form below it follows the pick', async () => {
    const base = fixtureAccounts();
    const codex = {
      name: 'codex',
      adding: 'Paste an OpenAI API key.',
      login: 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login',
      usageByToken: false,
      usageByLogin: true,
    };
    const accounts = {
      ...base,
      programs: [...base.programs, codex],
      accounts: [...base.accounts, { ...base.accounts[2], name: 'plan', program: 'codex', login: true, lasts: null }],
    };
    const page = await drawn(420, '', fixtureSettings(), accounts);
    const pick = page.querySelector<HTMLSelectElement>('select#account-program')!;
    const room = page.getBoundingClientRect();
    const at = pick.getBoundingClientRect();
    expect(at.width, 'the choice has a width').toBeGreaterThan(0);
    expect(at.left, 'the choice begins inside the window').toBeGreaterThanOrEqual(room.left);
    expect(at.right, 'the choice ends inside the window').toBeLessThanOrEqual(room.right);
    const set = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!;
    set.call(pick, 'codex');
    pick.dispatchEvent(new Event('change', { bubbles: true }));
    await expect.poll(() => page.querySelectorAll('.account-login-line').length, { interval: 5 }).toBe(1);
    expect(page.querySelector('.account-login')?.textContent).toContain('codex login');
    const row = [...page.querySelectorAll<HTMLElement>('table[aria-label="The accounts"] tbody tr')].find((r) =>
      r.children[1]?.textContent?.startsWith('plan'),
    )!;
    expect([row.children[1].textContent, row.children[2].textContent]).toEqual(['plan · login', 'codex']);
    expect(
      [...row.querySelectorAll('button')].map((b) => b.textContent),
      'an account of a program other than the account in use is taken by Use too',
    ).toEqual(['Use', 'On', 'Off', 'Remove']);
    expect(page.scrollWidth, 'the window does not scroll sideways for it').toBeLessThanOrEqual(page.clientWidth);
  });
});

describe('the keys of a program that reports no cost', () => {
  it('keep, inside a narrow window, a model long as it may be and its prices beside it', async () => {
    const settings = fixtureSettings();
    settings.programs = [
      ...settings.programs,
      { name: 'codex', priced: true, compactRange: [50_000, 1_000_000], logins: true, cacheMinutes: null },
    ];
    settings.tables.push({
      name: 'agents.programs.codex.models',
      leftOut: false,
      keys: [{ key: '1', written: '"gpt-6-luna"', running: null, change: { kind: 'name' } }],
    });
    const page = await drawn(420, 'codex login', settings, withLogin('codex login'), false);
    const view = page.querySelector<HTMLElement>('.view-page')!;
    const pick = () => page.querySelector<HTMLSelectElement>('select[aria-label="agents.programs.codex.models.1"]');
    const model = () => page.querySelector<HTMLInputElement>('input[aria-label="agents.programs.codex.models.1"]');
    await expect.poll(pick, { interval: 5 }).not.toBeNull();
    // A model the file does not name is typed where the pick says Other.
    const chosen = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value')!.set!;
    chosen.call(pick()!, OTHER);
    pick()!.dispatchEvent(new Event('change', { bubbles: true }));
    await expect.poll(model, { interval: 5 }).not.toBeNull();
    const typed = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    typed.call(model()!, 'gpt-6.2-a-model-with-a-rather-long-name');
    model()!.dispatchEvent(new Event('input', { bubbles: true }));
    const prices = () => page.querySelectorAll('[aria-label^="agents.programs.codex.prices."]');
    await expect.poll(() => prices().length, { interval: 5 }).toBe(3);
    const room = page.getBoundingClientRect();
    for (const box of page.querySelectorAll<HTMLElement>('[aria-label^="agents.programs.codex."]')) {
      const at = box.getBoundingClientRect();
      expect(at.width, `${box.getAttribute('aria-label')} has a width`).toBeGreaterThan(0);
      expect(at.left, `${box.getAttribute('aria-label')} begins inside the window`).toBeGreaterThanOrEqual(room.left);
      expect(at.right, `${box.getAttribute('aria-label')} ends inside the window`).toBeLessThanOrEqual(room.right);
    }
    // A longer model name makes the view no wider: a price's key is cut at the edge of its cell, whole on pointing at it.
    const named = view.scrollWidth;
    const longer = 'a-model-' + 'with-a-very-long-name-'.repeat(6);
    typed.call(model()!, longer);
    model()!.dispatchEvent(new Event('input', { bubbles: true }));
    await expect
      .poll(() => [...prices()].some((box) => box.getAttribute('aria-label')?.includes(longer)))
      .toBe(true);
    const beyond = [...view.querySelectorAll<HTMLElement>('*')]
      .filter((e) => e.getBoundingClientRect().right > room.right + 0.5)
      .slice(0, 6)
      .map((e) => `${e.tagName.toLowerCase()}.${e.className} ${e.getAttribute('aria-label') ?? ''}`.trim());
    expect(view.scrollWidth, `the view scrolls sideways more for a longer name; past the edge: ${beyond.join('; ')}`).toBeLessThanOrEqual(
      named,
    );
  });
});
