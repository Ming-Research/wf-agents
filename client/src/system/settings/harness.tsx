import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { vi } from 'vitest';

import { pickAccent, startAccent } from '../../accent';
import { RunoutsProvider } from '../../runouts';
import { type Source, SourceContext, sourceOf } from '../../works/source';
import type { Changed, Engine, Runout } from '../../works-api';
import type {
  AccountAsked,
  AccountDone,
  AccountsPage,
  OnRestart,
  ProgramFacts,
  SettingsChange,
  SettingsPage,
  SystemSource,
  WorksSpent,
} from '../api';
import { SystemSourceContext } from '../api';
import { fixtureAccounts, fixtureSettings, fixtureSystem, fixtureWorksSpent } from '../fixtures';
import { SettingsView } from '../SettingsView';

let unmounts: (() => void)[] = [];

/// Takes down the pages drawn, as when the page is left.
export function unmountAll() {
  for (const u of unmounts) u();
  unmounts = [];
}

/// What each test file of the view does after each test: takes the page down and forgets what the browser kept.
export function cleanUp() {
  unmountAll();
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  pickAccent(null);
  localStorage.clear();
  document.documentElement.removeAttribute('style');
  startAccent();
}

/// The engine as the fixtures' projects have it: `wf-agents` runs 2 of its slots (the file says 3) with one taken, `site` and
/// `notes` run one with none taken, and `drafts`, added to the file since the engine started, is not run.
export function settingsEngine(): Engine {
  return {
    slots: [
      { project: 'notes', slots: 1, taken: 0 },
      { project: 'site', slots: 1, taken: 0 },
      { project: 'wf-agents', slots: 2, taken: 1 },
    ],
    going: 1,
    pausedTogether: { byOwner: 0, byEngine: 0, since: null },
    keepWarm: true,
    architectAnswers: false,
  };
}

export interface SettingsSource {
  sent: SettingsChange[];
  asked: AccountAsked[];
  page: SettingsPage;
  accounts: AccountsPage;
  refuse: string | null;
  /// How an act on an account is answered: at once, as done or refused, or held until the test answers it.
  answer: (asked: AccountAsked) => Promise<AccountDone>;
  reads: number;
  /// The restarts asked for, each with what the works going on were to do.
  restarted: OnRestart[];
  /// What a restart is refused with, or none where it is done.
  refuseRestart: string | null;
  /// How many times the accounts were read, and looked under.
  accountReads: number;
  looks: number;
  source: SystemSource;
  /// What the engine says of its state, and how many times and with what failure it is read; and what the works that ended a
  /// round lately spent, read and refused the same way.
  engine: Engine;
  engineReads: number;
  refuseEngine: string | null;
  spent: WorksSpent | null;
  spentReads: number;
  /// The number of days back each read of what works spent asked for.
  spentAsked: number[];
  refuseSpent: string | null;
  /// The works' source, whose stream of changes the test says what happened down ([`SettingsSource.changed`]).
  works: Source;
  changed: (changed: Changed) => void;
}

export const DONE: AccountDone = { atLimit: false, resets: null, notLetGo: null };

/// An agents' program the engine knows, with what the page needs of its table's keys.
export const known = (name: string, own: Partial<ProgramFacts> = {}): ProgramFacts => ({
  name,
  priced: false,
  compactRange: [50_000, 1_000_000],
  logins: false,
  cacheMinutes: null,
  ...own,
});

/// The accounts page of the fixture with Claude, the program of the account in use, given this login command, and the usage it
/// says or not, of an account of either kind.
export function withLogin(login: string | null, usageReported = true): AccountsPage {
  const base = fixtureAccounts();
  return {
    ...base,
    programs: [{ ...base.programs[0], login, usageByToken: usageReported, usageByLogin: usageReported }],
  };
}

/// The accounts page of the fixture with Codex also an agents' program an account may be added for, by a login: the
/// account in use is of Claude, and one account of Codex's, `spare`, is among the accounts.
export function withCodex(): AccountsPage {
  const base = fixtureAccounts();
  const usage = base.accounts[2].usage;
  return {
    ...base,
    programs: [
      ...base.programs,
      {
        name: 'codex',
        adding: 'Paste an OpenAI API key.',
        login: 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login',
        usageByToken: false,
        usageByLogin: true,
      },
    ],
    accounts: [...base.accounts, { ...base.accounts[2], name: 'spare', program: 'codex', login: true, lasts: null, usage }],
  };
}

/// The settings' fixtures, with what is sent kept, a save answered as the test says, and the file read anew after it.
export function settingsSource(page: SettingsPage = fixtureSettings()): SettingsSource {
  const sent: SettingsChange[] = [];
  const asked: AccountAsked[] = [];
  const listening = new Set<(changed: Changed) => void>();
  const s: SettingsSource = {
    sent,
    asked,
    page,
    accounts: fixtureAccounts(),
    answer: async () => DONE,
    refuse: null,
    reads: 0,
    restarted: [],
    refuseRestart: null,
    accountReads: 0,
    looks: 0,
    engine: settingsEngine(),
    engineReads: 0,
    refuseEngine: null,
    spent: fixtureWorksSpent(),
    spentReads: 0,
    spentAsked: [],
    refuseSpent: null,
    works: {
      ...sourceOf(''),
      changes: (onChanged) => {
        listening.add(onChanged);
        return () => listening.delete(onChanged);
      },
      loadEngine: async () => {
        s.engineReads += 1;
        if (s.refuseEngine !== null) throw new Error(s.refuseEngine);
        return s.engine;
      },
    },
    changed: (changed) => listening.forEach((on) => on(changed)),
    source: {
      loadSystem: async (weeks: number[]) => fixtureSystem(weeks),
      loadUnderWay: async () => [],
      loadWorksSpent: async (days: number) => {
        s.spentReads += 1;
        s.spentAsked.push(days);
        if (s.refuseSpent !== null) throw new Error(s.refuseSpent);
        return s.spent;
      },
      loadSettings: async (): Promise<SettingsPage> => {
        s.reads += 1;
        return s.page;
      },
      saveSettings: async (change: SettingsChange) => {
        sent.push(change);
        if (s.refuse !== null) throw new Error(s.refuse);
        return { said: 'projects.wf-agents.slots = 4 instead of 3', committed: true };
      },
      restart: async (works: OnRestart) => {
        s.restarted.push(works);
        if (s.refuseRestart !== null) throw new Error(s.refuseRestart);
      },
      loadAccounts: async () => {
        s.accountReads += 1;
        return s.accounts;
      },
      account: async (act: AccountAsked) => {
        asked.push(act);
        return s.answer(act);
      },
      look: async () => {
        s.looks += 1;
        return { looking: [] };
      },
    },
  };
  return s;
}

export async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

/// Draws the Settings view over this source, with the windows the items the bar reads say run out before they reset, none
/// where a test says none.
export function draw(source: SystemSource, works?: Source, runouts: Runout[] = []): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  const quiet: Source = { ...sourceOf(''), changes: () => () => undefined, loadEngine: async () => settingsEngine() };
  // default: a test that gives no source of the works has the view read one with no works, no changes and the fixtures' engine.
  const reading = works ?? quiet;
  act(() =>
    root.render(
      <SourceContext.Provider value={reading}>
        <SystemSourceContext.Provider value={source}>
          <RunoutsProvider runouts={runouts}>
            <SettingsView />
          </RunoutsProvider>
        </SystemSourceContext.Provider>
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  return container;
}

/// Types into a box as the owner does.
export function type(box: HTMLInputElement | HTMLSelectElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), 'value')?.set;
  act(() => {
    setter?.call(box, value);
    box.dispatchEvent(new Event(box instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }));
  });
}

// A key that names a model with dots in it quotes the model, as the file writes it, and happy-dom takes no escaped
// quote in a selector's value: the label is compared, not put in a selector.
export function box(root: ParentNode, key: string): HTMLInputElement {
  const found = [...root.querySelectorAll('[aria-label]')].find((e) => e.getAttribute('aria-label') === key);
  // default: a key with no box on the page is null, which a test that looks for no box asserts.
  return (found ?? null) as HTMLInputElement;
}
/// The number a stepper shows, by its key.
export const stepperValue = (root: ParentNode, key: string) =>
  // default: a key whose box holds no stepper has no number, which a test that looks for none asserts.
  box(root, key).querySelector('.stepper-value')?.textContent ?? null;
/// Presses a stepper's More or Less until it shows this number, as the owner does.
export function stepTo(root: ParentNode, key: string, to: number) {
  for (let presses = 0; presses < 100; presses += 1) {
    const now = Number(stepperValue(root, key));
    if (now === to) return;
    const end = box(root, key).querySelector<HTMLButtonElement>(`button[aria-label="${to > now ? 'More' : 'Less'}"]`);
    if (end === null || end.disabled) throw new Error(`${key} goes no ${to > now ? 'higher' : 'lower'} than ${now}`);
    act(() => end.click());
  }
  throw new Error(`${key} did not reach ${to}`);
}
/// Presses a box of a table that is ticked or not, as the owner does, by its words.
export function tick(root: ParentNode, label: string) {
  act(() => box(root, label).click());
}
/// The rows of the accounts, not the row that adds one.
export const accountRows = (root: ParentNode) =>
  [...root.querySelectorAll('table[aria-label="The accounts"] tbody tr:not(.account-form)')];
export const buttons = (root: ParentNode) => [...root.querySelectorAll('button')].map((b) => b.textContent);
export const button = (root: ParentNode, text: string) =>
  [...root.querySelectorAll('button')].find((b) => b.textContent === text) as HTMLButtonElement;
export const accountBox = (root: ParentNode, what: 'name' | 'token') =>
  root.querySelector(`#account-${what}`) as HTMLInputElement;
/// Everything this browser keeps, as one text.
export const storedText = () =>
  Object.keys(localStorage)
    .map((key) => `${key}=${localStorage.getItem(key)}`)
    .join('\n');
/// The bar at the foot of the page; none while nothing is changed.
export const dock = (root: ParentNode) => root.querySelector<HTMLElement>('section.dock');
/// A button of the bar, by its words.
export function dockButton(root: ParentNode, text: string): HTMLButtonElement {
  // default: with no bar there are no buttons, so a test that looks for one finds none.
  const inBar = dock(root)?.querySelectorAll('button') ?? [];
  return [...inBar].find((b) => b.textContent === text) as HTMLButtonElement;
}
/// The bar's Save, which is not there while nothing is changed.
export const save = (root: ParentNode) => dockButton(root, 'Save');
/// The sections of the view, by their labels, in order.
export const parts = (root: ParentNode) => [...root.querySelectorAll<HTMLElement>('section.panel-part')];
export const labels = (root: ParentNode) => parts(root).map((p) => p.querySelector('h3')?.textContent);
export const part = (root: ParentNode, label: string) =>
  parts(root).find((p) => p.querySelector('h3')?.textContent === label) as HTMLElement;
/// The heads of a section, its own and its tables', in order.
export const heads = (root: ParentNode) => [...root.querySelectorAll('h4')].map((h) => h.textContent);
/// Each key of a table, with its value as the table shows it.
export const pairs = (table: Element) =>
  [...table.querySelectorAll('.pair')].map((p) => [p.querySelector('dt')?.textContent, p.querySelector('dd')?.textContent]);
