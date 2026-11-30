// The System view's entry for a project whose main head could not be read, in a real browser (Chromium): it stands under
// the title `Main of <project>` in the red of a failure, one entry with the red main of the same project, and is seen
// in the view: it has a size, is not hidden by the style, and lies inside the window across. A stand-in for the browser
// has no layout, so only here can an entry left out of what is drawn, or cut at the window's edge, be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { FIXTURES as WORKS, SourceContext } from '../works/source';
import { FIXTURES, SystemSourceContext, type SystemSource } from './api';
import { fixtureSystem } from './fixtures';
import { SystemView } from './SystemView';

const source: SystemSource = {
  ...FIXTURES,
  loadSystem: async (weeks) => ({
    ...fixtureSystem(weeks),
    redMain: [
      {
        project: 'Firn-wf',
        since: Date.now() - 3_600_000,
        tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
        waiting: [184],
      },
    ],
    unreadMain: [
      { project: 'Firn-wf', since: Date.now() - 600_000, why: 'GitHub answered 502' },
      { project: 'Other', since: Date.now() - 60_000, why: 'the network is down' },
    ],
  }),
};

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

/// What the entry of the project says, and whether it is seen where it stands.
const entry = (host: HTMLElement, project: string) => {
  const title = [...host.querySelectorAll('dt')].find((dt) => dt.textContent === `Main of ${project}`);
  const said = title?.nextElementSibling;
  if (!(said instanceof HTMLElement) || title === undefined) return null;
  const at = said.getBoundingClientRect();
  return {
    class: said.className,
    said: said.textContent?.replace(/\s+/g, ' ').trim(),
    shown:
      at.width > 0 &&
      at.height > 0 &&
      said.checkVisibility({ checkVisibilityCSS: true }) &&
      at.left >= 0 &&
      at.right <= window.innerWidth,
  };
};

describe('the System view, where the head of the main of a project could not be read', () => {
  it('says so under the title of the project, in red, in one entry with its red main, and shows it in the view', async () => {
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <SourceContext.Provider value={WORKS}>
          <SystemSourceContext.Provider value={source}>
            <SystemView period="week" />
          </SystemSourceContext.Provider>
        </SourceContext.Provider>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    await expect.poll(() => entry(host, 'Other')?.shown).toBe(true);
    const unread = entry(host, 'Other');
    expect(unread?.class).toBe('failed');
    expect(unread?.said).toContain('the network is down');
    // One entry for the project whose main is red and whose head could not be read: both facts, one title.
    const both = entry(host, 'Firn-wf');
    expect(both?.class).toBe('failed');
    expect(both?.shown).toBe(true);
    expect(both?.said).toContain('firn_runs_scripts fails on its head f4e3d6c01234');
    expect(both?.said).toContain('GitHub answered 502');
    expect([...host.querySelectorAll('dt')].filter((dt) => dt.textContent === 'Main of Firn-wf')).toHaveLength(1);
  });
});
