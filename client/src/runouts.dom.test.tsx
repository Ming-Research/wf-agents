// @vitest-environment happy-dom
import './dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Shell } from './App';
import { SystemSourceContext } from './system/api';
import { fixtureAccounts, fixtureSettingsOfAccounts } from './system/fixtures';
import { accountRows, cleanUp, settingsEngine, settingsSource, settle } from './system/settings/harness';
import { SettingsView } from './system/SettingsView';
import { fixtureItems } from './works/fixtures';
import { INTERFACE, SourceContext } from './works/source';
import type { Runout } from './works-api';

afterEach(cleanUp);

// The Settings view the shell holds marks the account that the items the bar reads say runs out before it resets, and no
// account before the items are read or while they say none: the one test of the wiring from the items to the row.
// Fails where the shell gives the view no windows, or the view reads them from another place than the items.
describe('the windows that run out before they reset', () => {
  it("reach the Settings view the shell holds from the items the bar reads, and mark the row of that account alone", async () => {
    // The test looks at the rows of the accounts: the page needs no more of the file than its `owner` table.
    const s = settingsSource(fixtureSettingsOfAccounts());
    const base = fixtureAccounts();
    s.accounts = base;
    const runouts: Runout[] = [
      { account: base.accounts[0].name, window: 'seven_day', usedPercent: 67, runsOut: base.now + 3 * 86_400_000, resets: base.now + 4 * 86_400_000 },
    ];
    const works = {
      ...INTERFACE,
      loadItems: async () => ({ ...fixtureItems(), runouts }),
      loadEngine: async () => settingsEngine(),
      changes: () => () => undefined,
    };
    const container = document.createElement('div');
    document.body.append(container);
    const root = createRoot(container);
    act(() =>
      root.render(
        <SourceContext.Provider value={works}>
          <SystemSourceContext.Provider value={s.source}>
            <Shell route={{ view: 'settings' }}>
              <SettingsView />
            </Shell>
          </SystemSourceContext.Provider>
        </SourceContext.Provider>,
      ),
    );
    const marked = () => accountRows(container).map((row) => row.querySelector('.runs-out') !== null);
    for (let i = 0; i < 4; i += 1) await settle();
    expect(marked()).toEqual(base.accounts.map((a) => a.name === runouts[0].account));
    expect(marked().filter(Boolean)).toHaveLength(1);
    act(() => root.unmount());
  });
});
