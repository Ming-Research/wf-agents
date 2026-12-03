// The accounts of the Settings view in a real browser (Chromium), where the page's styles apply and layout is the
// browser's own: the command that signs an account of a login in holds the path of the data directory twice, and keeps
// inside the window however long that path is, its button beside it. A stand-in for the browser has no layout, so only
// here can a command that runs past the window's edge be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { type Source, SourceContext, sourceOf } from '../works/source';
import { type SystemSource, SystemSourceContext } from './api';
import { fixtureAccounts, fixtureSettings, fixtureSystem } from './fixtures';
import { SettingsView } from './SettingsView';

let host: HTMLDivElement | undefined;
let root: Root | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
});

/// The Settings view in a host this wide, over accounts whose program signs a login in by this command.
async function drawn(width: number, login: string): Promise<HTMLElement> {
  const accounts = { ...fixtureAccounts(), login };
  const source: SystemSource = {
    loadSystem: async (weeks) => fixtureSystem(weeks),
    loadUnderWay: async () => [],
    loadSettings: async () => fixtureSettings(),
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
