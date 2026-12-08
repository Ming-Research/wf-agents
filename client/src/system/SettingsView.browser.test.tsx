// The Settings view in a real browser (Chromium), where the page's styles apply and layout is the browser's own: the
// command that signs an account of a login in holds the path of the data directory twice, and keeps inside the window
// however long that path is, its button beside it; and the keys of a program taken into use and the note of when it takes
// effect keep inside a narrow window. A stand-in for the browser has no layout, so only here can what runs past the
// window's edge be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { type Source, SourceContext, sourceOf } from '../works/source';
import { type SystemSource, SystemSourceContext } from './api';
import { fixtureAccounts, fixtureSettings, fixtureSystem } from './fixtures';
import type { SettingsPage } from './api';
import { SettingsView } from './SettingsView';

let host: HTMLDivElement | undefined;
let root: Root | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
});

/// The Settings view in a host this wide, over accounts whose program signs a login in by this command, and settings as
/// the file gives them.
async function drawn(width: number, login: string, settings: SettingsPage = fixtureSettings()): Promise<HTMLElement> {
  const accounts = { ...fixtureAccounts(), login };
  const source: SystemSource = {
    loadSystem: async (weeks) => fixtureSystem(weeks),
    loadUnderWay: async () => [],
    loadSettings: async () => settings,
    saveSettings: async () => ({ said: '', committed: false }),
    loadAccounts: async () => accounts,
    account: async () => ({ atLimit: false, resets: null, notLetGo: null }),
    look: async () => ({ looking: [] }),
  };
  const works: Source = { ...sourceOf(''), changes: () => () => undefined };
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
  await expect.poll(() => host!.querySelectorAll('.account-add').length).toBe(2);
  return host;
}

describe('the accounts of the Settings view', () => {
  it('keeps the command that signs a login in inside a narrow window, with its button beside it, however long the path', async () => {
    // A data directory whose path is one long word, which a command that names it twice cannot break at a space.
    const path = `/Users/someone/${'a-directory-with-a-long-name/'.repeat(5)}wf-agents-data/logins/{name}`;
    const page = await drawn(420, `mkdir -p ${path} && CODEX_HOME=${path} codex login`);
    const login = page.querySelectorAll<HTMLElement>('.account-add')[1];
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

describe('the keys of a program taken into use', () => {
  it('keep, with the note of when the choice takes effect, inside a narrow window, a model long as it may be and its prices beside it', async () => {
    const settings = fixtureSettings();
    settings.programs = [
      ...settings.programs,
      { name: 'codex', tabled: false, priced: true, compactRange: [50_000, 1_000_000], logins: true },
    ];
    const page = await drawn(420, 'codex login', settings);
    const view = page.querySelector<HTMLElement>('.view-page')!;
    const choice = page.querySelector<HTMLSelectElement>('select[aria-label="agents.program"]')!;
    choice.value = 'codex';
    choice.dispatchEvent(new Event('change', { bubbles: true }));
    const model = () => page.querySelector<HTMLInputElement>('[aria-label="agents.programs.codex.models.1"]');
    await expect.poll(model).not.toBeNull();
    const typed = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    typed.call(model()!, 'gpt-6.2-a-model-with-a-rather-long-name');
    model()!.dispatchEvent(new Event('input', { bubbles: true }));
    const prices = () => page.querySelectorAll('[aria-label^="agents.programs.codex.prices."]');
    await expect.poll(() => prices().length).toBe(3);
    const room = page.getBoundingClientRect();
    for (const box of page.querySelectorAll<HTMLElement>('[aria-label^="agents.programs.codex."]')) {
      const at = box.getBoundingClientRect();
      expect(at.width, `${box.getAttribute('aria-label')} has a width`).toBeGreaterThan(0);
      expect(at.left, `${box.getAttribute('aria-label')} begins inside the window`).toBeGreaterThanOrEqual(room.left);
      expect(at.right, `${box.getAttribute('aria-label')} ends inside the window`).toBeLessThanOrEqual(room.right);
    }
    const note = page.querySelector<HTMLElement>('.program-note')!;
    const says = note.getBoundingClientRect();
    expect(says.left, 'the note begins inside the window').toBeGreaterThanOrEqual(room.left);
    expect(says.right, 'the note ends inside the window').toBeLessThanOrEqual(room.right);
    expect(note.scrollWidth, 'the note is cut at its edge').toBeLessThanOrEqual(note.clientWidth);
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
