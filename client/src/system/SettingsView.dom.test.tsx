// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it, vi } from 'vitest';

import { DEFAULT_ACCENT, ownName, pickAccent, PRESETS, startAccent, type Theme, TONES, tones } from '../accent';
import { type Source, SourceContext, sourceOf } from '../works/source';
import type { Changed } from '../works-api';
import type {
  AccountAsked,
  AccountDone,
  AccountsPage,
  AccountUsage,
  ProgramFacts,
  SettingsChange,
  SettingsPage,
  SystemSource,
} from './api';
import { SystemSourceContext } from './api';
import declarationFile from '../../../wf-agents.toml?raw';
import { fixtureAccounts, fixtureProjects, fixtureSettings, fixtureSystem } from './fixtures';
import { SettingsView } from './SettingsView';
import { writtenValue } from './written';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  vi.unstubAllGlobals();
  pickAccent(null);
  localStorage.clear();
  document.documentElement.removeAttribute('style');
  startAccent();
});

interface SettingsSource {
  sent: SettingsChange[];
  asked: AccountAsked[];
  page: SettingsPage;
  accounts: AccountsPage;
  refuse: string | null;
  /// How an act on an account is answered: at once, as done or refused, or held until the test answers it.
  answer: (asked: AccountAsked) => Promise<AccountDone>;
  reads: number;
  /// How many times the accounts were read, and looked under.
  accountReads: number;
  looks: number;
  source: SystemSource;
  /// The works' source, whose stream of changes the test says what happened down ([`SettingsSource.changed`]).
  works: Source;
  changed: (changed: Changed) => void;
}

const DONE: AccountDone = { atLimit: false, resets: null, notLetGo: null };

/// An agents' program the engine knows, the file giving its table unless the test says it does not.
const known = (name: string, own: Partial<ProgramFacts> = {}): ProgramFacts => ({
  name,
  tabled: true,
  priced: false,
  compactRange: [50_000, 1_000_000],
  logins: false,
  ...own,
});

/// The accounts page of the fixture with Claude, the program the engine runs, given this login command, and the usage it
/// says or not.
function withLogin(login: string | null, usageReported = true): AccountsPage {
  const base = fixtureAccounts();
  return { ...base, programs: [{ ...base.programs[0], login, usageReported }] };
}

/// The accounts page of the fixture with Codex also an agents' program an account may be added for, by a login: the
/// engine runs Claude, and one account of Codex's, `plan`, is among the accounts.
function withCodex(): AccountsPage {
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
        usageReported: false,
      },
    ],
    accounts: [...base.accounts, { ...base.accounts[2], name: 'plan', program: 'codex', login: true, lasts: null, usage }],
  };
}

/// The settings' fixtures, with what is sent kept, a save answered as the test says, and the file read anew after it.
function settingsSource(page: SettingsPage = fixtureSettings()): SettingsSource {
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
    accountReads: 0,
    looks: 0,
    works: {
      ...sourceOf(''),
      changes: (onChanged) => {
        listening.add(onChanged);
        return () => listening.delete(onChanged);
      },
    },
    changed: (changed) => listening.forEach((on) => on(changed)),
    source: {
      loadSystem: async (weeks: number[]) => fixtureSystem(weeks),
      loadUnderWay: async () => [],
      loadSettings: async (): Promise<SettingsPage> => {
        s.reads += 1;
        return s.page;
      },
      saveSettings: async (change: SettingsChange) => {
        sent.push(change);
        if (s.refuse !== null) throw new Error(s.refuse);
        return { said: 'projects.wf-agents.slots = 4 instead of 3', committed: true };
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

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function draw(source: SystemSource, works?: Source): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  const quiet: Source = { ...sourceOf(''), changes: () => () => undefined };
  act(() =>
    root.render(
      <SourceContext.Provider value={works ?? quiet}>
        <SystemSourceContext.Provider value={source}>
          <SettingsView />
        </SystemSourceContext.Provider>
      </SourceContext.Provider>,
    ),
  );
  unmounts.push(() => act(() => root.unmount()));
  return container;
}

/// Types into a box as the owner does.
function type(box: HTMLInputElement | HTMLSelectElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(box), 'value')?.set;
  act(() => {
    setter?.call(box, value);
    box.dispatchEvent(new Event(box instanceof HTMLSelectElement ? 'change' : 'input', { bubbles: true }));
  });
}

// A key that names a model with dots in it quotes the model, as the file writes it, and happy-dom takes no escaped
// quote in a selector's value: the label is compared, not put in a selector.
const box = (root: ParentNode, key: string) =>
  ([...root.querySelectorAll('[aria-label]')].find((e) => e.getAttribute('aria-label') === key) ??
    null) as HTMLInputElement;
const accountRows = (root: ParentNode) => [...root.querySelectorAll('table[aria-label="The accounts"] tbody tr')];
const buttons = (root: ParentNode) => [...root.querySelectorAll('button')].map((b) => b.textContent);
const button = (root: ParentNode, text: string) =>
  [...root.querySelectorAll('button')].find((b) => b.textContent === text) as HTMLButtonElement;
const accountBox = (root: ParentNode, what: 'name' | 'token') =>
  root.querySelector(`#account-${what}`) as HTMLInputElement;
/// Everything this browser keeps, as one text.
const storedText = () =>
  Object.keys(localStorage)
    .map((key) => `${key}=${localStorage.getItem(key)}`)
    .join('\n');
const save = (root: ParentNode) =>
  [...root.querySelectorAll('.view-line button')].find((b) => b.textContent === 'Save') as HTMLButtonElement;
/// The sections of the view, by their labels, in order.
const parts = (root: ParentNode) => [...root.querySelectorAll<HTMLElement>('section.panel-part')];
const labels = (root: ParentNode) => parts(root).map((p) => p.querySelector('h3')?.textContent);
const part = (root: ParentNode, label: string) =>
  parts(root).find((p) => p.querySelector('h3')?.textContent === label) as HTMLElement;
/// The heads of a section, its own and its tables', in order.
const heads = (root: ParentNode) => [...root.querySelectorAll('h4')].map((h) => h.textContent);
/// Each key of a table, with its value as the table shows it.
const pairs = (table: Element) =>
  [...table.querySelectorAll('.pair')].map((p) => [p.querySelector('dt')?.textContent, p.querySelector('dd')?.textContent]);

describe('the Settings view', () => {
  it('shows each key the page changes in a box, and the rest of the file as it writes it, with what the engine runs with', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(page.querySelector('.view-facts')?.textContent).toBe('/data/install.toml');
    expect(box(page, 'projects.wf-agents.slots').value).toBe('3');
    expect(box(page, 'owner.language').value).toBe('Chinese');
    expect(box(page, 'items.highest_level').value).toBe('3');
    // The highest level one round may run at, which the file leaves out, is a box all the same, with nothing picked.
    expect(box(page, 'agents.highest_level').value).toBe('');
    expect(box(page, 'agents.highest_level').querySelector('option')?.textContent).toBe('left out');
    expect(box(page, 'agents.highest_level').closest('tr')?.lastElementChild?.textContent).toBe(
      ' · left out of the file',
    );
    // A project's slots are in its section, beside the project, with what the engine runs with: a save gives them to
    // it at once.
    const slots = box(page, 'projects.wf-agents.slots').closest('tr')!;
    expect(slots.lastElementChild?.textContent).toBe('2');
    expect(slots.lastElementChild?.getAttribute('title')).toBe('The engine runs with this now: a save here gives it at once');
    expect(slots.closest('section.panel-part')?.querySelector('h3 .mono')?.textContent).toBe('wf-agents');
    expect(part(page, 'Changed here').querySelector('[aria-label="projects.wf-agents.slots"]')).toBeNull();
    // Each level's context at which a session is compacted is a box of its own.
    expect(['1', '2', '3'].map((level) => box(page, `agents.programs.claude.compact_at.${level}`).value)).toEqual([
      '500000',
      '500000',
      '500000',
    ]);
    expect(box(page, 'agents.programs.claude.compact_at.2').getAttribute('inputmode')).toBe('numeric');
    const fileOnly = [...part(page, 'Changed in install.toml only').querySelectorAll('.file-table')];
    expect(fileOnly.map((t) => t.querySelector('h4')?.textContent)).toEqual([
      '[agents]',
      '[agents.levels.1]',
      '[agents.levels.2]',
      '[agents.levels.3]',
      '[agents.programs.claude]',
      '[items]',
    ]);
    const agents = fileOnly[0];
    expect([...agents.querySelectorAll('dt')].map((d) => d.textContent)).toEqual(['env', 'work_budget_usd']);
    expect([...fileOnly[4].querySelectorAll('dt')].map((d) => d.textContent)).toEqual(['warm_minutes']);
    // The command that starts a program is a box of its own.
    expect(box(page, 'agents.programs.claude.command').value).toBe('claude');
    expect(page.textContent).toContain('"upstream"');
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toBe('Nothing is changed yet');
  });

  it('picks the program the rounds run with among those the engine knows, and saves it as a name', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('other')];
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    const program = box(page, 'agents.program');
    expect(program.tagName).toBe('SELECT');
    expect(program.value).toBe('claude');
    expect([...program.querySelectorAll('option')].map((o) => o.textContent)).toEqual(['claude', 'other']);
    type(program, 'other');
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'agents.program', value: 'other' }] }]);
  });

  it('opens the keys of the table of a program the file gives none of while it is chosen, each to be written with the program, and saves them with it in one request', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('codex', { tabled: false, priced: true, logins: true })];
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    const choice = box(page, 'agents.program');
    expect([...choice.querySelectorAll('option')].map((o) => o.textContent)).toEqual(['claude', 'codex']);
    expect(box(page, 'agents.programs.codex.command')).toBeNull();
    expect(page.querySelector('.program-note')).toBeNull();
    type(choice, 'codex');
    // The command starts as the program's name; each level's model and context are to be written, and each says what
    // its program takes of the context on pointing.
    expect(box(page, 'agents.programs.codex.command').value).toBe('codex');
    expect(['1', '2', '3'].map((l) => box(page, `agents.programs.codex.models.${l}`).value)).toEqual(['', '', '']);
    expect(box(page, 'agents.programs.codex.compact_at.2').getAttribute('inputmode')).toBe('numeric');
    expect(box(page, 'agents.programs.codex.compact_at.1').title).toBe(
      'codex compacts a session within 50000 and 1000000 tokens',
    );
    expect(box(page, 'agents.programs.claude.compact_at.1').title).toBe(
      'claude compacts a session within 50000 and 1000000 tokens',
    );
    expect(box(page, 'agents.programs.codex.models.1').closest('tr')?.lastElementChild?.textContent).toBe(
      'written with the choice',
    );
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toBe('A value is not one the key may have');
    expect(page.querySelector('.program-note')?.textContent).toBe(
      "codex runs the agents from the engine's next start; until then the engine runs claude. Every work is held as the engine starts, until you let it go on. " +
        'No account is in use for codex until one is added for it under the accounts below, which can be done now, and taken once the engine runs it: ' +
        'codex takes an account of a token or of a login. The accounts added for claude are kept, and are used again where the engine runs it.',
    );
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-a');
    // A model with no prices opens its three, as a level of a program already given does, under a key quoted where the
    // name holds a dot; a model two levels name opens them once.
    expect(
      box(page, 'agents.programs.codex.prices."gpt-6.2-a".input').closest('tr')?.lastElementChild?.textContent,
    ).toBe('written with the choice');
    type(box(page, 'agents.programs.codex.models.2'), 'gpt-b');
    type(box(page, 'agents.programs.codex.models.3'), 'gpt-b');
    expect(page.querySelectorAll('[aria-label="agents.programs.codex.prices.gpt-b.input"]').length).toBe(1);
    for (const [key, value] of [
      ['prices."gpt-6.2-a".input', '1.5'],
      ['prices."gpt-6.2-a".cached', '0.15'],
      ['prices."gpt-6.2-a".output', '6'],
      ['prices.gpt-b.input', '2'],
      ['prices.gpt-b.cached', '0.2'],
      ['prices.gpt-b.output', '8'],
      ['compact_at.1', '100000'],
      ['compact_at.2', '200000'],
      ['compact_at.3', '200000'],
    ]) {
      type(box(page, `agents.programs.codex.${key}`), value);
    }
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    const set = (key: string, value: string | number) => ({ key: `agents.programs.codex.${key}`, value });
    expect(s.sent).toEqual([
      {
        base: 'fixture',
        set: [
          { key: 'agents.program', value: 'codex' },
          set('command', 'codex'),
          set('models.1', 'gpt-6.2-a'),
          set('prices."gpt-6.2-a".input', 1.5),
          set('prices."gpt-6.2-a".cached', 0.15),
          set('prices."gpt-6.2-a".output', 6),
          set('models.2', 'gpt-b'),
          set('prices.gpt-b.input', 2),
          set('prices.gpt-b.cached', 0.2),
          set('prices.gpt-b.output', 8),
          set('models.3', 'gpt-b'),
          set('compact_at.1', 100000),
          set('compact_at.2', 200000),
          set('compact_at.3', 200000),
        ],
      },
    ]);
  });

  it('opens no prices for a program that reports its cost, and says no login where it has none', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('plain', { tabled: false })];
    const page = draw(settingsSource(page0).source);
    await settle();
    type(box(page, 'agents.program'), 'plain');
    type(box(page, 'agents.programs.plain.models.1'), 'small');
    expect(page.querySelector('[aria-label^="agents.programs.plain.prices"]')).toBeNull();
    expect(page.querySelector('.program-note')?.textContent).toContain('plain takes an account of a token. The accounts');
  });

  it('keeps what was typed for a program through choosing another and a reload, and shows and writes only the chosen one', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('codex', { tabled: false, priced: true })];
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.program'), 'codex');
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-a');
    type(box(page, 'agents.programs.codex.prices.gpt-a.input'), '1.5');
    // Chosen back, the program's keys and the note go, nothing is changed, and what was typed is kept.
    type(box(page, 'agents.program'), 'claude');
    expect(box(page, 'agents.programs.codex.models.1')).toBeNull();
    expect(box(page, 'agents.programs.codex.prices.gpt-a.input')).toBeNull();
    expect(page.querySelector('.program-note')).toBeNull();
    expect(save(page).title).toBe('Nothing is changed yet');
    expect(JSON.parse(localStorage.getItem('settings-draft') ?? '{}')).toEqual({
      'agents.programs.codex.models.1': 'gpt-a',
      'agents.programs.codex.prices.gpt-a.input': '1.5',
    });
    type(box(page, 'agents.program'), 'codex');
    expect(box(page, 'agents.programs.codex.models.1').value).toBe('gpt-a');
    expect(box(page, 'agents.programs.codex.prices.gpt-a.input').value).toBe('1.5');
    // A reload of the page draws the keys again with what was typed.
    const again = draw(s.source);
    await settle();
    expect(box(again, 'agents.program').value).toBe('codex');
    expect(box(again, 'agents.programs.codex.models.1').value).toBe('gpt-a');
    expect(box(again, 'agents.programs.codex.prices.gpt-a.input').value).toBe('1.5');
  });

  it('says nothing of a choice the engine already runs, and the note names the program the engine runs, not the file\'s', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('other')];
    const agents = page0.tables.find((t) => t.name === 'agents')!;
    // The file says `other`, which the engine, started before, does not run yet.
    agents.keys = agents.keys.map((k) => (k.key === 'program' ? { ...k, written: '"other"', running: '"claude"' } : k));
    const page = draw(settingsSource(page0).source);
    await settle();
    expect(box(page, 'agents.program').value).toBe('other');
    expect(page.querySelector('.program-note')?.textContent).toContain('until then the engine runs claude');
    type(box(page, 'agents.program'), 'claude');
    expect(page.querySelector('.program-note')).toBeNull();
  });

  it('saves only what changed, a count as a number, and says what was done', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    type(box(page, 'projects.wf-agents.slots'), 'four');
    expect(save(page).disabled).toBe(true);
    expect(page.querySelector('ul.failed')?.textContent).toBe('projects.wf-agents.slots is a whole number');
    type(box(page, 'projects.wf-agents.slots'), '4');
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([{ base: 'fixture', set: [{ key: 'projects.wf-agents.slots', value: 4 }] }]);
    expect(page.querySelector('.said')?.textContent).toBe(
      'Saved: projects.wf-agents.slots = 4 instead of 3, and committed. The engine runs with it now.',
    );
    expect(s.reads).toBe(2);
  });

  it('sends a list of names as a list and dollars as a number, and says only the slots are run now where it saved other keys too', async () => {
    const page0 = fixtureSettings();
    const agents = page0.tables.find((t) => t.name === 'agents')!;
    agents.keys.push(
      { key: 'env', written: '["HTTPS_PROXY"]', running: null, change: { kind: 'names' }, takes: 'atStart' },
      { key: 'let_on_allowance_usd', written: '20.0', running: null, change: { kind: 'dollars' }, takes: 'atStart' },
    );
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.env'), 'HTTPS_PROXY, RUSTUP_HOME');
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
    type(box(page, 'projects.wf-agents.slots'), '4');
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

  it('changes a level of a program that reports no cost to a model with no prices together with its three prices, in one save', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('codex', { priced: true })];
    const price = (written: string) => ({ written, running: null, change: { kind: 'price' as const } });
    page0.tables.push(
      {
        name: 'agents.programs.codex.models',
        leftOut: false,
        keys: [{ key: '1', written: '"gpt-6-luna"', running: null, change: { kind: 'name' } }],
      },
      {
        name: 'agents.programs.codex.compact_at',
        leftOut: false,
        keys: [{ key: '1', written: '230000', running: null, change: { kind: 'count' } }],
      },
      {
        name: 'agents.programs.codex.prices.gpt-6-luna',
        leftOut: false,
        keys: [
          { key: 'input', ...price('0.25') },
          { key: 'cached', ...price('0.025') },
          { key: 'output', ...price('2.0') },
        ],
      },
    );
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    // The prices the file gives of the level's model are boxes beside it; none is opened while the model has them.
    expect(box(page, 'agents.programs.codex.prices.gpt-6-luna.output').value).toBe('2.0');
    const sol = 'agents.programs.codex.prices."gpt-6.2-sol"';
    expect(box(page, `${sol}.input`)).toBeNull();
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    // The model has no prices: its three are opened right after its level, to be written with it.
    const rows = [...page.querySelectorAll('table[aria-label="The settings the page changes"] tbody tr')];
    const at = rows.findIndex((r) => r.querySelector('[aria-label="agents.programs.codex.models.1"]') !== null);
    expect(rows.slice(at + 1, at + 4).map((r) => r.querySelector('input')?.getAttribute('aria-label'))).toEqual([
      `${sol}.input`,
      `${sol}.cached`,
      `${sol}.output`,
    ]);
    expect(rows[at + 1].lastElementChild?.textContent).toBe('written with the model');
    expect(box(page, `${sol}.input`).getAttribute('inputmode')).toBe('decimal');
    expect(save(page).disabled).toBe(true);
    expect([...page.querySelectorAll('ul.failed li')].map((l) => l.textContent)).toEqual(
      ['input', 'cached', 'output'].map((p) => `${sol}.${p} is a number of dollars a million tokens, none below nothing`),
    );
    // Given back a model the file gives prices of, the level opens none, and nothing is changed.
    type(box(page, `${sol}.input`), '9');
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6-luna');
    expect(box(page, `${sol}.input`)).toBeNull();
    expect(save(page).title).toBe('Nothing is changed yet');
    type(box(page, 'agents.programs.codex.models.1'), 'gpt-6.2-sol');
    expect(box(page, `${sol}.input`).value).toBe('');
    type(box(page, `${sol}.input`), '1.25');
    type(box(page, `${sol}.cached`), '0.125');
    type(box(page, `${sol}.output`), '10');
    expect(save(page).disabled).toBe(false);
    act(() => save(page).click());
    await settle();
    expect(s.sent).toEqual([
      {
        base: 'fixture',
        set: [
          { key: 'agents.programs.codex.models.1', value: 'gpt-6.2-sol' },
          { key: `${sol}.input`, value: 1.25 },
          { key: `${sol}.cached`, value: 0.125 },
          { key: `${sol}.output`, value: 10 },
        ],
      },
    ]);
  });

  it('says that the file could not be read again after a refusal, with why, and that what is shown is from before', async () => {
    const s = settingsSource();
    s.refuse = 'install.toml changed since the page read it: read it again, and change it then';
    const page = draw(s.source);
    await settle();
    type(box(page, 'projects.wf-agents.slots'), '5');
    s.source.loadSettings = async () => {
      throw new Error('the engine is not running');
    };
    act(() => save(page).click());
    await settle();
    expect(page.querySelector('.read-failed')?.textContent).toBe(
      'The settings could not be read again: the engine is not running. What is shown is from before.',
    );
  });

  it('keeps what was typed through a refusal, the file changed under it, and a reload, and drops a key the file now has', async () => {
    const s = settingsSource();
    s.refuse = 'install.toml changed since the page read it: read it again, and change it then';
    const page = draw(s.source);
    await settle();
    type(box(page, 'owner.language'), 'English');
    type(box(page, 'projects.wf-agents.slots'), '5');
    // Someone changed the file: the save is refused, the file read anew, and what was typed stays on it.
    const changed = fixtureSettings();
    changed.base = 'changed';
    const items = changed.tables.find((t) => t.name === 'items')!;
    items.keys = items.keys.map((k) => (k.key === 'default_level' ? { ...k, written: '"1"' } : k));
    s.page = changed;
    act(() => save(page).click());
    await settle();
    expect(page.querySelector('p.failed')?.textContent).toBe(`Refused: ${s.refuse}`);
    expect(box(page, 'owner.language').value).toBe('English');
    expect(box(page, 'projects.wf-agents.slots').value).toBe('5');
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
    // Typed again and the page drawn anew, as on a reload: what was typed comes back, but a key whose value the file
    // now has is no longer a change.
    type(box(page, 'owner.language'), 'French');
    type(box(page, 'projects.wf-agents.slots'), '6');
    const later = fixtureSettings();
    later.base = 'later';
    const own = later.projects.find((p) => p.name === 'wf-agents')!.tables[0];
    own.keys = own.keys.map((k) => (k.key === 'slots' ? { ...k, written: '6' } : k));
    s.page = later;
    const again = draw(s.source);
    await settle();
    expect(box(again, 'owner.language').value).toBe('French');
    expect(box(again, 'projects.wf-agents.slots').value).toBe('6');
    expect(JSON.parse(localStorage.getItem('settings-draft') ?? '{}')).toEqual({ 'owner.language': 'French' });
  });

  it('saves nothing onto changes not committed, and says the file does not read', async () => {
    const s = settingsSource({ ...fixtureSettings(), git: { committed: false }, unreadable: 'items.unknown: no such key' });
    const page = draw(s.source);
    await settle();
    type(box(page, 'projects.wf-agents.slots'), '4');
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toContain('has changes not committed');
    expect(page.querySelector('.read-failed')).toBeNull();
    expect(page.querySelector('.view-fault')?.textContent).toBe('The file does not read as settings: items.unknown: no such key');
  });

  it("gives each project a section after the installation's: its tables of the file, then its declaration as the engine read it, key by key as written", async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    expect(labels(page)).toEqual([
      'Changed here',
      'Changed in install.toml only',
      'Project wf-agents',
      'Project site',
      'Project notes',
      'Project drafts',
      'Accent, kept in this browser',
    ]);
    expect(part(page, 'Changed in install.toml only').textContent).not.toContain('projects.');
    const own = part(page, 'Project wf-agents');
    expect(own.querySelector('h3 .mono')?.textContent).toBe('wf-agents');
    expect(heads(own)).toEqual([
      'Changed here',
      'Changed in install.toml only',
      '[projects.wf-agents]',
      '[projects.wf-agents.github]',
      'Changed in wf-agents.toml only',
      'top level',
      '[files.guide]',
      '[files.constitution]',
      '[project]',
      '[tests]',
      '[ci.fast]',
      '[ci.full]',
      '[pull_request]',
      '[protected]',
      '[heavy]',
      '[environment]',
    ]);
    const declared = own.querySelectorAll('h4.label')[2] as HTMLElement;
    expect(declared.title).toBe(
      'The engine read it from refs/remotes/origin/main:wf-agents.toml as it started or as main last moved, and runs with it until main gains one it can use',
    );
    // The installation's tables of the project as its other tables are shown, a key it leaves out with what the engine
    // runs with; the declaration's keys each with its value as written, one over lines kept so, and nothing beside it.
    const tables = [...own.querySelectorAll('.file-table')];
    expect(pairs(tables[0])).toEqual([
      ['repo', '"/path/to/wf-agents"'],
      ['main', '"main"'],
      ['allowed_config', 'left out · runs with []'],
    ]);
    const written = (table: string, key: string) => [key, writtenValue(declarationFile, table, key)];
    expect(pairs(tables[2])).toEqual([written('', 'tree')]);
    expect(pairs(tables[6])).toEqual([written('tests', 'paths')]);
    expect(pairs(tables[6])[0][1], 'the paths of the tests are written over lines in the file, and shown so').toContain('\n');
    expect(pairs(tables[9])).toEqual([written('pull_request', 'merge_method'), written('pull_request', 'delete_branch')]);
    expect(pairs(tables[10]), 'the paths the project protects are those of the file').toEqual([written('protected', 'paths')]);
    // The one box of the project's section is its slots, beside the project; the rest only the files change.
    expect([...own.querySelectorAll('input, select, button')].map((b) => b.getAttribute('aria-label'))).toEqual([
      'projects.wf-agents.slots',
    ]);
  });

  it('says why the engine holds a project, in its words, and that it read no declaration of one the file named only since it started', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const notes = part(page, 'Project notes');
    expect(heads(notes)).toEqual([
      'Changed here',
      'Changed in install.toml only',
      '[projects.notes]',
      'Changed in wf-agents.toml only',
    ]);
    const held = fixtureProjects().find((p) => p.name === 'notes')!.declaration;
    if (held.kind !== 'held') throw new Error('The fixtures hold the project notes');
    expect(notes.querySelector('p.failed')?.textContent).toBe(
      `Held, its works paused until the engine starts with its declaration mended: ${held.why}`,
    );
    expect((notes.querySelectorAll('h4.label')[2] as HTMLElement).title).toBe(
      "The engine reads it from the project's main as it starts and again as main moves, and runs with the last it could use",
    );
    const drafts = part(page, 'Project drafts');
    expect(heads(drafts)).toEqual([
      'Changed here',
      'Changed in install.toml only',
      '[projects.drafts]',
      'Changed in wf-agents.toml only',
    ]);
    expect(pairs(drafts.querySelector('.file-table')!)).toEqual([
      ['repo', '"/path/to/drafts" · runs with none'],
      ['main', '"main" · runs with none'],
    ]);
    expect(drafts.querySelector('p.failed')).toBeNull();
    expect(drafts.querySelector('p.muted')?.textContent).toBe(
      "Not read: the engine reads a project's declaration as it starts, and the file did not name this project then.",
    );
  });

  it('shows one project alone, a table its declaration writes with no keys by its head, and none where there is no project', async () => {
    const site = fixtureProjects().find((p) => p.name === 'site')!;
    const one = draw(settingsSource({ ...fixtureSettings(), projects: [site] }).source);
    await settle();
    expect(labels(one)).toEqual([
      'Changed here',
      'Changed in install.toml only',
      'Project site',
      'Accent, kept in this browser',
    ]);
    const tables = [...part(one, 'Project site').querySelectorAll('.file-table')];
    expect(tables.map((t) => t.querySelector('h4')?.textContent).slice(-2)).toEqual(['[heavy]', '[environment]']);
    expect(pairs(tables[tables.length - 1])).toEqual([]);
    const none = draw(settingsSource({ ...fixtureSettings(), projects: [] }).source);
    await settle();
    expect(labels(none)).toEqual(['Changed here', 'Changed in install.toml only', 'Accent, kept in this browser']);
  });

  it('lists the accounts: the one in use marked, the usage of each, and a token ending within a month', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const rows = accountRows(page);
    const heads = [...page.querySelectorAll('table[aria-label="The accounts"] thead th')].map((h) => h.textContent);
    expect(heads).toEqual(['Account', 'Usage', '']);
    expect(rows.map((r) => r.firstElementChild?.querySelector('.mono')?.textContent)).toEqual(['work', 'home', 'old']);
    expect(rows[0].querySelector('.account-in-use')?.textContent).toBe('in use');
    expect(rows[0].querySelector('button')).toBeNull();
    expect(buttons(rows[1])).toEqual(['Use', 'Remove']);
    // Each window the service named, by its own name, with how long until it resets and when, on one line; the whole
    // line and when it was said on pointing.
    const work = rows[0].children[1] as HTMLElement;
    expect(work.textContent).toMatch(
      /^five_hour 20% · resets in (2h 0m|1h 59m) \(\d\d-\d\d \d\d:\d\d\) · seven_day 67% · resets in (4d 0h|3d 23h) \(\d\d-\d\d \d\d:\d\d\)$/,
    );
    expect(work.title.split('\n')).toEqual([work.textContent, expect.stringMatching(/^Said by the service /)]);
    expect(work.querySelector('.warn-text')).toBeNull();
    // The engine's limit, and a window the service no longer lets through, in the look of a warning, which pointing
    // explains.
    const home = rows[1].children[1] as HTMLElement;
    expect(home.textContent).toMatch(/^at its limit · resets in [^·]+ · seven_day 100% · resets in [^·]+$/);
    const warned = [...home.querySelectorAll('.warn-text')].map((w) => w.textContent?.split(' ')[0]);
    expect(warned).toEqual(['at', 'seven_day']);
    expect(home.title).toContain('In the look of a warning: the account at its limit, or a window the service lets');
    expect(rows[2].children[1].textContent).toBe('not seen');
    // The token added 350 days ago ends within a month: its row says so beside its name, in the look of a warning; when
    // each was added and until when its token lasts is said on pointing.
    expect(rows[2].children[0].querySelector('.warn-text')?.textContent).toMatch(/^ · its token ends in (15d 0h|14d 23h)$/);
    expect(rows[0].children[0].querySelector('.warn-text')).toBeNull();
    expect((rows[0].children[0] as HTMLElement).title).toMatch(/^Added [-\d]+ [:\d]+; its token lasts until [-\d]+ [:\d]+\.$/);
    expect(page.textContent).not.toContain('No account is');
    // How to get a token is said in the program's words, its command in the monospace to copy.
    const adding = page.querySelector('.account-add + p') as HTMLElement;
    expect(adding.textContent).toBe(
      'Run claude setup-token while the browser is signed in to that account, and paste the token it prints.',
    );
    expect(adding.querySelector('code.mono')?.textContent).toBe('claude setup-token');
  });

  it('offers a login only where the program has one: the command with the name typed in it, and the account added by it', async () => {
    const plain = draw(settingsSource().source);
    await settle();
    expect(plain.querySelectorAll('.account-add').length).toBe(1);
    expect(buttons(plain)).not.toContain('Add login');
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    s.accounts = withLogin(command);
    const page = draw(s.source);
    await settle();
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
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
    expect(page.querySelector('.account-add ~ [role="status"]')?.textContent).toBe(
      'Checking the login: this may take up to two minutes.',
    );
    await settle();
    expect(page.querySelector('.said')?.textContent).toBe('Added plan.');
    expect(accountBox(page, 'name').value).toBe('');
  });

  // The program an account is added for is picked in the form, which starts at the program the engine runs: the words under
  // the form, the login command and the button follow the pick, what is asked names it, and an account of the program the
  // engine does not run is marked with it and has no Use, its mark saying why. Fails where the account is added for the program
  // the engine runs whatever is picked, or the words stay those of the engine's program.
  it('adds an account for the program picked, whichever the engine runs, and marks the account of the other program', async () => {
    const s = settingsSource();
    s.accounts = withCodex();
    const page = draw(s.source);
    await settle();
    const pick = page.querySelector('select#account-program') as HTMLSelectElement;
    expect([...pick.options].map((o) => o.value)).toEqual(['claude', 'codex']);
    expect(pick.value).toBe('claude');
    expect(buttons(page)).not.toContain('Add login');
    expect((page.querySelector('.account-add + p') as HTMLElement).textContent).toContain('claude setup-token');
    type(pick, 'codex');
    expect(pick.value).toBe('codex');
    expect((page.querySelector('.account-add + p') as HTMLElement).textContent).toBe('Paste an OpenAI API key.');
    type(accountBox(page, 'name'), 'second');
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
    expect(login.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/second && CODEX_HOME=/data/logins/second codex login',
    );
    act(() => button(login, 'Add login').click());
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'codex', name: 'second' }]);
    await settle();
    type(accountBox(page, 'name'), 'key');
    type(accountBox(page, 'token'), 'sk-proj-secret');
    act(() => button(page.querySelector('.account-add')!, 'Add').click());
    expect(s.asked[1]).toEqual({ kind: 'add', program: 'codex', name: 'key', token: 'sk-proj-secret' });
    await settle();
    // The rows say their program, and the row of the program the engine does not run has no Use: its program mark says why.
    const rows = accountRows(page);
    expect(rows[0].children[0].textContent).toBe('work · claude');
    expect((rows[0].children[0] as HTMLElement).title).toContain('Added for claude.');
    expect(rows[3].children[0].textContent).toBe('plan · codex · login');
    expect(buttons(rows[3] as HTMLElement)).toEqual(['Remove']);
    expect((rows[3].children[0].querySelector('span.muted') as HTMLElement).title).toBe(
      'Added for codex, which the engine does not run (it runs claude): only an item pinned to it runs under it',
    );
    expect(button(rows[1] as HTMLElement, 'Use').disabled).toBe(false);
    expect(button(rows[3] as HTMLElement, 'Remove').disabled).toBe(false);
  });

  it('says of an account of a login that it is one, that its spend is counted at API prices and, once its look failed, how to sign it in again', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const quiet: AccountUsage = { seen: null, windows: [], atLimit: null, looking: false, failed: null, cannotRun: false };
    const failed = 'Your access token could not be refreshed. Please log out and sign in again.';
    const offline = "The network does not reach the agents' service.";
    const login = (name: string, usage = quiet) => ({ ...base.accounts[2], name, login: true, lasts: null, usage });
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
    expect(rows[0].children[0].textContent).toBe('work');
    expect((rows[0].children[0] as HTMLElement).title).toMatch(/its token lasts until/);
    // A login's row says it is one, and on pointing what it costs; it has no end of its own to warn of.
    expect(rows[1].children[0].textContent).toBe('plan · login');
    const title = (rows[1].children[0] as HTMLElement).title;
    expect(title).toContain('counted at API prices');
    expect(title).not.toContain('its token lasts');
    expect(rows[1].children[0].querySelector('.warn-text')).toBeNull();
    // Where the program says nothing of the usage, a row says so and not that none was seen.
    expect(rows[1].children[1].textContent).toBe('no usage reported');
    expect(rows[0].children[1].textContent).toContain('five_hour');
    // Nothing to sign in again where its look found nothing wrong; where it failed, the command, for its name.
    expect(rows[1].children[0].textContent).not.toContain('Sign it in again');
    const again = rows[2].children[0].querySelector('.small') as HTMLElement;
    expect(again.textContent).toBe(
      'Sign it in again: mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    );
    expect(again.querySelector('code.mono')?.textContent).toBe(
      'mkdir -p /data/logins/lapsed && CODEX_HOME=/data/logins/lapsed codex login',
    );
    expect(rows[2].children[1].textContent).toBe('failed');
    // A look that failed for a network that is down is said as failed, and holds no command: signing in again mends no
    // network, and the next look finds the login well.
    expect(rows[3].children[0].textContent).toBe('away · login');
    expect(rows[3].children[1].textContent).toBe('failed');
    expect((rows[3].children[1] as HTMLElement).title).toContain(offline);
    // Removing one says what goes with it.
    act(() => button(rows[1] as HTMLElement, 'Remove').click());
    expect(accountRows(page)[1].textContent).toContain('Remove plan and its sign-in?');
  });

  it("says how to get a token in the words of the program in use, and of a token with no end, no end", async () => {
    const s = settingsSource();
    const sentence =
      "Make an API key on OpenAI's API keys page (platform.openai.com/api-keys) for the account, and paste it: it has " +
      'no end, and lasts until it is deleted there.';
    const claude = fixtureAccounts().programs[0];
    s.accounts = {
      ...fixtureAccounts(),
      programs: [{ ...claude, adding: sentence }],
      accounts: fixtureAccounts().accounts.map((a) => ({ ...a, lasts: null })),
    };
    const page = draw(s.source);
    await settle();
    const adding = page.querySelector('.account-add + p') as HTMLElement;
    expect(adding.textContent).toBe(sentence);
    expect(adding.querySelector('code')).toBeNull();
    // The token added 350 days ago, which would end within a month were it Claude's, has no end, and no row warns.
    const rows = accountRows(page);
    expect(rows.map((r) => r.children[0].querySelector('.warn-text'))).toEqual([null, null, null]);
    // Pointed at, each row says only when it was added: no "lasts until".
    for (const r of rows) expect((r.children[0] as HTMLElement).title).toMatch(/^Added [-\d]+ [:\d]+\.$/);
    type(accountBox(page, 'name'), 'key');
    expect(button(page, 'Add').title).toBe("Paste the account's token");
  });

  it('looks under the accounts as it opens, says a look under way and one that failed, and reads them again on a change', async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const failed = 'The network does not reach the agents\' service.';
    const looking = { seen: null, windows: [], atLimit: null, looking: true, failed: null, cannotRun: false };
    accounts.accounts[1] = { ...accounts.accounts[1], limit: null, usage: looking };
    accounts.accounts[2] = { ...accounts.accounts[2], usage: { ...looking, looking: false, failed } };
    s.accounts = accounts;
    const page = draw(s.source, s.works);
    await settle();
    expect(s.looks).toBe(1);
    expect(accountRows(page)[1].children[1].textContent).toBe('looking');
    // A failed look is one word in the look of a failure, its why on pointing.
    const away = accountRows(page)[2].children[1] as HTMLElement;
    expect(away.textContent).toBe('failed');
    expect(away.querySelector('.failed')?.textContent).toBe('failed');
    expect(away.title).toBe(`failed\nThe latest look under it failed: ${failed}`);
    // The looks come back: the engine says the accounts changed, and the view reads them again; a change of the works
    // alone reads nothing.
    const reads = s.accountReads;
    s.accounts = fixtureAccounts();
    act(() => s.changed({ works: [1], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(s.accountReads).toBe(reads);
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    expect(s.accountReads).toBe(reads + 1);
    expect(accountRows(page)[1].children[1].textContent).toContain('seven_day 100%');
    expect(s.looks, 'looked once, as it opened').toBe(1);
  });

  it('shows a limit the service named no window of, and says where a look was refused', async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const old = accounts.accounts[2];
    const atLimit = { resets: accounts.now + 3 * 60 * 60_000 };
    accounts.accounts[2] = { ...old, usage: { ...old.usage, seen: accounts.now, atLimit } };
    s.accounts = accounts;
    s.source.look = async () => {
      throw new Error('The engine has stopped.');
    };
    const page = draw(s.source);
    await settle();
    const spent = accountRows(page)[2].children[1] as HTMLElement;
    expect(spent.textContent).toMatch(/^at its limit · resets in (3h 0m|2h 59m) \(\d\d-\d\d \d\d:\d\d\)$/);
    expect(spent.querySelector('.warn-text')?.textContent).toBe(spent.textContent);
    expect(page.querySelector('[role="alert"]')?.textContent).toBe(
      'The usage was not looked at: The engine has stopped.',
    );
  });

  it('counts down to a reset while the view stays open, and says a reset that has passed', async () => {
    vi.useFakeTimers({ toFake: ['Date', 'setInterval', 'clearInterval'] });
    try {
      const s = settingsSource();
      const accounts = fixtureAccounts();
      const old = accounts.accounts[2];
      const windows = [
        { name: 'five_hour', utilization: 0.5, resets: accounts.now + 90 * 60_000, allowed: true },
        { name: 'seven_day', utilization: 0.1, resets: accounts.now - 60_000, allowed: true },
      ];
      accounts.accounts[2] = { ...old, usage: { ...old.usage, seen: accounts.now, windows } };
      s.accounts = accounts;
      const page = draw(s.source);
      await settle();
      const cell = accountRows(page)[2].children[1];
      expect(cell.textContent).toMatch(
        /^five_hour 50% · resets in 1h 30m \(\d\d-\d\d \d\d:\d\d\) · seven_day 10% · reset \d\d-\d\d \d\d:\d\d$/,
      );
      act(() => vi.advanceTimersByTime(10 * 60_000));
      expect(cell.textContent).toMatch(/^five_hour 50% · resets in 1h 20m /);
    } finally {
      vi.useRealTimers();
    }
  });

  it('lets the engine move to another account at a limit only as the owner switches it, off until then, and says it at once', async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    const row = page.querySelector('.account-moving') as HTMLElement;
    expect(row.textContent).toContain('Move on at the limit');
    const choice = (text: string) => button(row, text);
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
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    expect((page.querySelector('.account-moving') as HTMLElement).querySelector('[aria-pressed="true"]')?.textContent).toBe(
      'On',
    );
    act(() => button(page.querySelector('.account-moving')!, 'Off').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'setMovingOn', on: false });
  });

  it("lists the engine's moves, newest first, only where there are any, each with the reset of the limit it left as the table says it", async () => {
    const s = settingsSource();
    const page = draw(s.source, s.works);
    await settle();
    const moves = () => [...page.querySelectorAll('table[aria-label="The engine\'s moves"] tbody tr')];
    expect(moves()).toEqual([]);
    expect(page.querySelector('table[aria-label="The engine\'s moves"]')).toBeNull();
    const accounts = fixtureAccounts();
    s.accounts = {
      ...accounts,
      movingOn: true,
      moves: [
        { at: accounts.now - 60_000, from: 'work', to: 'home', leftResets: accounts.now + 2 * 24 * 3_600_000 },
        { at: accounts.now - 9 * 3_600_000, from: 'home', to: 'work', leftResets: accounts.now - 3_600_000 },
        { at: accounts.now - 30 * 3_600_000, from: 'old', to: 'home', leftResets: null },
      ],
    };
    act(() => s.changed({ works: [], items: false, copies: false, accounts: true, observations: false }));
    await settle();
    const cells = moves().map((tr) => [...tr.children].map((td) => td.textContent));
    expect(cells).toHaveLength(3);
    expect(cells[0].slice(1)).toEqual([
      'work',
      'home',
      expect.stringMatching(/^reached its usage limit, resets in (1d 23h|2d 0h) \(\d\d-\d\d \d\d:\d\d\)$/),
    ]);
    // A reset that has passed is said as the table says it, not as one to come.
    expect(cells[1][3]).toMatch(/^reached its usage limit, reset \d\d-\d\d \d\d:\d\d$/);
    expect(cells[2].slice(1)).toEqual(['old', 'home', 'reached its usage limit']);
  });

  // The way back in is for a login: a token whose look failed is mended by a new token, not by signing in, and a page
  // whose program has no login command has none to give. Reference: acceptance 14 of the work (the row of a login
  // account whose latest check failed shows the command, for its name).
  it('gives the sign-in command only on the failed row of a login, and none where the program has no login command', async () => {
    const s = settingsSource();
    const command = 'mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login';
    const base = fixtureAccounts();
    const failed: AccountUsage = {
      seen: null,
      windows: [],
      atLimit: null,
      looking: false,
      failed: 'API Error: 401 Unauthorized',
      cannotRun: true,
    };
    const row = (name: string, login: boolean) => ({ ...base.accounts[2], name, login, lasts: null, usage: failed });
    s.accounts = { ...withLogin(null), accounts: [row('key', false), row('plan', true)], inUse: 'key' };
    const page = draw(s.source);
    await settle();
    expect(page.textContent).not.toContain('Sign it in again');
    s.accounts = { ...withLogin(command), accounts: s.accounts.accounts, inUse: 'key' };
    const again = draw(s.source);
    await settle();
    const rows = accountRows(again);
    expect(rows[0].children[0].textContent).toBe('key');
    expect(rows[1].children[0].textContent).toBe(
      'plan · loginSign it in again: mkdir -p /data/logins/plan && CODEX_HOME=/data/logins/plan codex login',
    );
  });

  // The owner pastes a token in the box beside the form of a login, and presses Add login: the engine is asked for a
  // login alone, and no token is sent or kept anywhere. A login refused leaves the name typed, for the owner to sign in
  // and press again. Reference: the typed-words rule of the design tree (a secret is kept nowhere) and acceptance 4.
  it('asks for a login with no token, though one is typed beside it, and keeps the name where the login is refused', async () => {
    const s = settingsSource();
    s.accounts = withLogin('mkdir -p /data/logins/{name} && CODEX_HOME=/data/logins/{name} codex login');
    s.answer = async () => {
      throw new Error('No account was added: the login was refused: /data/logins/plan holds no sign-in (auth.json).');
    };
    const page = draw(s.source);
    await settle();
    type(accountBox(page, 'name'), 'plan');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    const login = page.querySelectorAll('.account-add')[1] as HTMLElement;
    act(() => button(login, 'Add login').click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'addLogin', program: 'claude', name: 'plan' }]);
    expect(JSON.stringify(s.asked)).not.toContain('sk-ant');
    expect(storedText()).not.toContain('sk-ant');
    expect(accountBox(page, 'name').value).toBe('plan');
    expect(page.querySelector('[role="alert"]')?.textContent).toContain('holds no sign-in (auth.json)');
  });

  // A login whose directory is in use by a round is removed all the same and its sign-in let go of later: the row's
  // words say its sign-in, not a token or the keychain, which the account never had. Reference: acceptance 15.
  it('says of a login removed while a round runs in it that its sign-in stays in its directory, with the engine\'s words', async () => {
    const s = settingsSource();
    const base = fixtureAccounts();
    s.accounts = { ...base, accounts: [base.accounts[0], { ...base.accounts[2], name: 'plan', login: true, lasts: null }] };
    s.answer = async () => ({
      atLimit: false,
      resets: null,
      notLetGo: 'plan: the login directory of plan is in use by a round',
    });
    const page = draw(s.source);
    await settle();
    act(() => button(accountRows(page)[1], 'Remove').click());
    act(() => button(accountRows(page)[1], 'Remove it').click());
    await settle();
    const said = page.querySelector('[role="alert"]')?.textContent ?? '';
    expect(said).toContain('Removed plan, but its sign-in is still in its login directory');
    expect(said).toContain('the login directory of plan is in use by a round');
    expect(said).not.toContain('keychain');
  });

  it('takes an account at once with Use, and asks once beside an account before removing it', async () => {
    const s = settingsSource();
    const page = draw(s.source);
    await settle();
    const use = button(accountRows(page)[1], 'Use');
    expect(use.title).toBe(
      "Run the agents under home from now on: each line's next round writes its session to home's cache",
    );
    act(() => use.click());
    await settle();
    expect(s.asked).toEqual([{ kind: 'take', name: 'home' }]);
    expect(page.querySelector('.said')?.textContent).toBe('The agents run under home.');
    act(() => button(accountRows(page)[2], 'Remove').click());
    expect(accountRows(page)[2].querySelector('.ask-line')?.textContent).toContain('Remove old and its token?');
    act(() => button(accountRows(page)[2], 'Cancel').click());
    expect(accountRows(page)[2].querySelector('.ask-line')).toBeNull();
    expect(s.asked).toHaveLength(1);
    act(() => button(accountRows(page)[2], 'Remove').click());
    act(() => button(accountRows(page)[2], 'Remove it').click());
    await settle();
    expect(s.asked[s.asked.length - 1]).toEqual({ kind: 'remove', name: 'old' });
    expect(page.querySelector('.said')?.textContent).toBe('Removed old.');
  });

  it('adds an account: says it is checking the token, then what came of it, and keeps the name typed but never the token', async () => {
    const s = settingsSource();
    const held: { answer?: (done: AccountDone) => void } = {};
    s.answer = () => new Promise((resolve) => (held.answer = resolve));
    const page = draw(s.source);
    await settle();
    const add = () => button(page.querySelector('.account-add')!, 'Add');
    expect(add().disabled).toBe(true);
    type(accountBox(page, 'name'), 'max');
    expect(add().title).toBe("Paste the account's token");
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(accountBox(page, 'token').type).toBe('password');
    expect(storedText()).toContain('max');
    expect(storedText()).not.toContain('sk-ant');
    act(() => add().click());
    expect(s.asked).toEqual([{ kind: 'add', program: 'claude', name: 'max', token: 'sk-ant-oat01-secret' }]);
    expect(page.querySelector('.account-add ~ [role="status"]')?.textContent).toBe(
      'Checking the token: this may take up to two minutes.',
    );
    expect(add().disabled).toBe(true);
    await act(async () => held.answer?.({ atLimit: true, resets: Date.UTC(2026, 10, 19, 15), notLetGo: null }));
    await settle();
    expect(page.querySelector('.said')?.textContent).toMatch(
      /^Added max: its token is at its usage limit, which resets in (3h 0m|2h 59m) \(\d\d-\d\d \d\d:\d\d\)\.$/,
    );
    expect(accountBox(page, 'token').value).toBe('');
    expect(accountBox(page, 'name').value).toBe('');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('says the engine\'s words where a token is refused or could not be checked, and a name that is no name or is taken', async () => {
    const s = settingsSource();
    s.answer = async () => {
      throw new Error('No account was added: the service refused the token: Invalid bearer token.');
    };
    const page = draw(s.source);
    await settle();
    const add = () => button(page.querySelector('.account-add')!, 'Add');
    type(accountBox(page, 'name'), 'Max!');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    expect(add().title).toBe('A name is small letters, digits and dashes, beginning with a letter or a digit');
    type(accountBox(page, 'name'), 'home');
    expect(add().title).toBe('An account named home is added already');
    type(accountBox(page, 'name'), 'max');
    act(() => add().click());
    await settle();
    expect(page.querySelector('.account-add ~ .failed')?.textContent).toBe(
      'Refused: No account was added: the service refused the token: Invalid bearer token.',
    );
    s.answer = async () => {
      throw new Error(
        'No account was added: the token could not be checked, so it was not kept: offline; add it again.',
      );
    };
    act(() => add().click());
    await settle();
    expect(page.querySelector('.account-add ~ [role="alert"]')?.textContent).toContain('could not be checked');
    expect(storedText()).not.toContain('sk-ant');
  });

  it('says in one line that no round runs while no account is in use, and why none can be added where none can', async () => {
    const s = settingsSource();
    const missing = '/usr/bin/security is not on this system, and no token can be kept in the login keychain';
    s.accounts = { ...fixtureAccounts(), accounts: [], inUse: null, closed: missing };
    const page = draw(s.source);
    await settle();
    expect(accountRows(page)).toEqual([]);
    expect(page.textContent).toContain("No account is in use, and no agent's round runs until one is.");
    expect(page.textContent).not.toContain('sign-in');
    type(accountBox(page, 'name'), 'max');
    type(accountBox(page, 'token'), 'sk-ant-oat01-secret');
    const add = button(page.querySelector('.account-add')!, 'Add');
    expect(add.disabled).toBe(true);
    expect(add.title).toBe(missing);
    expect(page.textContent).toContain(`No account can be added or taken, and no agent runs: ${missing}`);
  });

  it("says in the look of a failure that a removed account's token is still kept, and shows no limit past its reset", async () => {
    const s = settingsSource();
    const accounts = fixtureAccounts();
    const home = accounts.accounts[1];
    accounts.accounts[1] = { ...home, limit: { since: accounts.now - 7_200_000, resets: accounts.now - 1 } };
    s.accounts = accounts;
    s.answer = async () => ({ atLimit: false, resets: null, notLetGo: 'old: User interaction is not allowed.' });
    const page = draw(s.source);
    await settle();
    expect(accountRows(page)[1].children[1].textContent).not.toContain('at its limit');
    expect(accountRows(page)[1].children[1].textContent).toContain('seven_day 100%');
    act(() => button(accountRows(page)[2], 'Remove').click());
    act(() => button(accountRows(page)[2], 'Remove it').click());
    await settle();
    const said = page.querySelector('.account-add ~ [role="alert"]');
    expect(said?.className).toBe('failed');
    expect(said?.textContent).toBe(
      'Removed old, but a token is still in the keychain, and is let go of again at the next removal and as the ' +
        'engine starts: old: User interaction is not allowed.',
    );
  });
});

/// The tones the root has of the accent, each by its name, or none where it has none set.
function onRoot(): Record<string, string> {
  const style = document.documentElement.style;
  return Object.fromEntries(
    (['light', 'dark'] as Theme[]).flatMap((theme) =>
      Object.keys(TONES[theme])
        .map((tone) => [ownName(theme, tone), style.getPropertyValue(ownName(theme, tone))])
        .filter(([, v]) => v !== ''),
    ),
  );
}

/// The tones a colour gives, as the root is to have them.
function given(colour: string): Record<string, string> {
  const t = tones(colour);
  return Object.fromEntries(
    (['light', 'dark'] as Theme[]).flatMap((theme) =>
      Object.keys(TONES[theme]).map((tone) => [ownName(theme, tone), t[theme][tone]]),
    ),
  );
}

const choices = (root: ParentNode) =>
  [...root.querySelectorAll('[aria-label="The accent, kept in this browser"] button')] as HTMLButtonElement[];
const choice = (root: ParentNode, name: string) =>
  choices(root).find((b) => b.textContent === name) as HTMLButtonElement;
const pressed = (root: ParentNode) =>
  choices(root)
    .filter((b) => b.getAttribute('aria-pressed') === 'true')
    .map((b) => b.textContent);
const ownBox = (root: ParentNode) => root.querySelector('input.accent-box') as HTMLInputElement;
const alerts = (root: ParentNode) =>
  [...root.querySelectorAll('.accent-pick ~ [role="alert"]')].map((a) => a.textContent?.replace(/\s+/g, ' '));

/// Picks a colour in the browser's picker: each step of a drag sends `input`, and closing the picker `change`.
function pickOwn(root: ParentNode, colour: string, close = true) {
  const box = ownBox(root);
  act(() => {
    box.value = colour;
    box.dispatchEvent(new Event('input', { bubbles: true }));
    if (close) box.dispatchEvent(new Event('change', { bubbles: true }));
  });
}

describe("the Settings view's accent", () => {
  it('stands last once the file is read or could not be, in the default accent at first, with nothing set on the root', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const parts = [...page.querySelectorAll('.panel-part-label')].map((h) => h.textContent);
    expect(parts.at(-1)).toBe('Accent, kept in this browser');
    expect(choices(page).map((b) => b.textContent)).toEqual(['Blue', 'Indigo', 'Violet', 'Purple']);
    expect(pressed(page)).toEqual(['Blue']);
    expect(ownBox(page).value).toBe(DEFAULT_ACCENT);
    expect(onRoot()).toEqual({});
    // Each preset's mark is the accent it gives, in light and in dark.
    const marks = choices(page).map((b) => b.querySelector('.accent-mark') as HTMLElement);
    expect(
      marks.map((m) => [m.style.getPropertyValue('--accent-mark'), m.style.getPropertyValue('--accent-mark-dark')]),
    ).toEqual(PRESETS.map((p) => [tones(p.colour).light.accent, tones(p.colour).dark.accent]));

    // While the file is read, the part waits with the rest, so that it does not stand first and then move.
    const reading = settingsSource();
    reading.source.loadSettings = () => new Promise<SettingsPage>(() => undefined);
    const waiting = draw(reading.source);
    await settle();
    expect(waiting.querySelector('.message')?.textContent).toBe('Reading the settings');
    expect(waiting.querySelector('.accent-pick')).toBeNull();

    const s = settingsSource();
    s.source.loadSettings = async () => {
      throw new Error('the engine is not running');
    };
    const unreadable = draw(s.source);
    await settle();
    expect(unreadable.querySelector('.message')?.textContent).toBe(
      'The page could not read the settings: the engine is not running',
    );
    expect(pressed(unreadable)).toEqual(['Blue']);
  });

  it('draws the page in a preset as it is pressed, outside what Save writes, keeps it, and has it again as the page starts anew', async () => {
    const page = draw(settingsSource().source);
    await settle();
    const violet = PRESETS[2];
    act(() => choice(page, 'Violet').click());
    expect(onRoot()).toEqual(given(violet.colour));
    expect(onRoot()['--own-accent']).toBe(violet.colour);
    expect(pressed(page)).toEqual(['Violet']);
    expect(ownBox(page).value).toBe(violet.colour);
    expect(localStorage.getItem('wf-agents.accent')).toBe(violet.colour);
    expect(save(page).disabled).toBe(true);
    expect(save(page).title).toBe('Nothing is changed yet');

    // The page started anew: the root as the browser loads it, the accent read from what this browser keeps.
    for (const u of unmounts) u();
    unmounts = [];
    document.documentElement.removeAttribute('style');
    startAccent();
    expect(onRoot()).toEqual(given(violet.colour));
    const again = draw(settingsSource().source);
    await settle();
    expect(pressed(again)).toEqual(['Violet']);

    act(() => choice(again, 'Blue').click());
    expect(onRoot()).toEqual({});
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
    expect(pressed(again)).toEqual(['Blue']);
  });

  it("takes a colour of the owner's own as the picker closes, and leaves one near a meaning untaken, saying why once", async () => {
    const page = draw(settingsSource().source);
    await settle();
    // A step of a drag in the picker takes nothing yet.
    pickOwn(page, '#1e3a8a', false);
    expect(onRoot()).toEqual({});
    pickOwn(page, '#1e3a8a');
    expect(onRoot()).toEqual(given('#1e3a8a'));
    expect(pressed(page)).toEqual([]);
    expect(page.querySelector('.accent-own')?.classList.contains('accent-own-taken')).toBe(true);
    expect(localStorage.getItem('wf-agents.accent')).toBe('#1e3a8a');
    expect(alerts(page)).toEqual([]);

    pickOwn(page, '#ec4899');
    expect(onRoot()).toEqual(given('#1e3a8a'));
    expect(localStorage.getItem('wf-agents.accent')).toBe('#1e3a8a');
    expect(ownBox(page).value).toBe('#1e3a8a');
    expect(alerts(page)).toEqual([
      '#ec4899 is too near the red of a problem, which keeps its meaning: the accent stays as it was, and takes a colour from blue to purple.',
    ]);
    pickOwn(page, '#808080');
    expect(alerts(page)).toEqual([
      '#808080 is too grey to stand apart from the muted words and a pause: the accent stays as it was, and takes a colour from blue to purple.',
    ]);

    act(() => choice(page, 'Indigo').click());
    expect(alerts(page)).toEqual([]);
    expect(pressed(page)).toEqual(['Indigo']);
    expect(page.querySelector('.accent-own')?.classList.contains('accent-own-taken')).toBe(false);
    // The default accent picked as one's own is the default: nothing set, nothing kept.
    pickOwn(page, DEFAULT_ACCENT.toUpperCase());
    expect(onRoot()).toEqual({});
    expect(pressed(page)).toEqual(['Blue']);
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
  });

  it('takes a kept value that is not a colour as none, one in capitals as itself, and says of a kept colour refused now why the page is in its default accent', async () => {
    localStorage.setItem('wf-agents.accent', PRESETS[1].colour.toUpperCase());
    startAccent();
    expect(onRoot()).toEqual(given(PRESETS[1].colour));
    localStorage.setItem('wf-agents.accent', 'blue');
    startAccent();
    expect(onRoot()).toEqual({});
    const page = draw(settingsSource().source);
    await settle();
    expect(pressed(page)).toEqual(['Blue']);
    expect(alerts(page)).toEqual([]);
    for (const u of unmounts) u();
    unmounts = [];

    localStorage.setItem('wf-agents.accent', '#e5484d');
    startAccent();
    expect(onRoot()).toEqual({});
    const refused = draw(settingsSource().source);
    await settle();
    expect(pressed(refused)).toEqual(['Blue']);
    expect(alerts(refused)).toEqual([
      'The colour kept in this browser is refused now: #e5484d is too near the red of a problem, which keeps its meaning. The page is drawn in its own blue until another is picked.',
    ]);
    act(() => choice(refused, 'Purple').click());
    expect(alerts(refused)).toEqual([]);
  });

  it('draws the page in a colour picked where the browser keeps nothing, and throws nothing', async () => {
    const refuse = () => {
      throw new Error('the browser keeps nothing here');
    };
    vi.stubGlobal('localStorage', {
      getItem: refuse,
      setItem: refuse,
      removeItem: refuse,
      clear: refuse,
      key: refuse,
      length: 0,
    });
    startAccent();
    const page = draw(settingsSource().source);
    await settle();
    act(() => choice(page, 'Purple').click());
    expect(onRoot()).toEqual(given(PRESETS[3].colour));
    expect(pressed(page)).toEqual(['Purple']);
    vi.unstubAllGlobals();
    expect(localStorage.getItem('wf-agents.accent')).toBeNull();
  });
});

describe("the Settings view's keys of a program taken into use, for model names the owner may type", () => {
  // What the engine reads of a saved file is the prices of the model by the name its models key gives, so a model typed
  // with spaces round it must reach the engine as one name in both the model's key and its prices' keys. The reference is
  // the TOML quoting of a key (a key is bare only of letters, digits, dashes and underscores) and the engine's reader,
  // which looks a model's prices up by the exact name. Fails where the name sent as the model is not the name the prices
  // are sent under.
  it('sends a model typed with spaces round it under the same name in its key and in its prices', async () => {
    const page0 = fixtureSettings();
    page0.programs = [known('claude'), known('codex', { tabled: false, priced: true })];
    const s = settingsSource(page0);
    const page = draw(s.source);
    await settle();
    type(box(page, 'agents.program'), 'codex');
    type(box(page, 'agents.programs.codex.models.1'), '  big  ');
    type(box(page, 'agents.programs.codex.models.2'), 'big');
    type(box(page, 'agents.programs.codex.models.3'), 'big');
    for (const level of ['1', '2', '3']) type(box(page, `agents.programs.codex.compact_at.${level}`), '100000');
    const priced = [...page.querySelectorAll('[aria-label]')]
      .map((e) => e.getAttribute('aria-label') ?? '')
      .filter((label) => label.startsWith('agents.programs.codex.prices.'));
    for (const label of priced) type(box(page, label), '1');
    act(() => save(page).click());
    await settle();
    const set = s.sent[0].set;
    const model = set.find((x) => x.key === 'agents.programs.codex.models.1')?.value;
    expect(typeof model).toBe('string');
    const quoted = /^[A-Za-z0-9_-]+$/.test(model as string) ? (model as string) : JSON.stringify(model);
    const prices = set.filter((x) => x.key.startsWith('agents.programs.codex.prices.')).map((x) => x.key);
    expect(prices.length).toBeGreaterThan(0);
    for (const key of prices) {
      expect(
        key.startsWith(`agents.programs.codex.prices.${quoted}.`) ||
          // The three levels name `big` too, whose prices are the ones typed once.
          key.startsWith('agents.programs.codex.prices.big.'),
        `${key} for the model ${JSON.stringify(model)}`,
      ).toBe(true);
    }
    // The model of level 1 has prices under its own name, whichever name that is.
    expect(
      prices.some((key) => key.startsWith(`agents.programs.codex.prices.${quoted}.`)),
      `no price is sent under the model ${JSON.stringify(model)}: ${prices.join(', ')}`,
    ).toBe(true);
  });
});
