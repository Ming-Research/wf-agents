// The System view's entry for a project whose main head could not be read, in a real browser (Chromium): it stands under
// the title `Main of <project>` in the red of a failure, one entry with the red main of the same project, and is seen
// in the view: it has a size, is not hidden by the style, and lies inside the window across. A stand-in for the browser
// has no layout, so only here can an entry left out of what is drawn, or cut at the window's edge, be seen.
//
// And the three tiles of the commits that came into main outside the flow, of the merges main does not hold and of the
// commits not by the installation's identity: each is seen, and the list it unfolds, with a subject far longer than the
// window, lies inside the window across.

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
    unreadableMain: [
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
    const unreadable = entry(host, 'Other');
    expect(unreadable?.class).toBe('failed');
    expect(unreadable?.said).toContain('the network is down');
    // One entry for the project whose main is red and whose head could not be read: both facts, one title.
    const both = entry(host, 'Firn-wf');
    expect(both?.class).toBe('failed');
    expect(both?.shown).toBe(true);
    expect(both?.said).toContain('firn_runs_scripts fails on its head f4e3d6c01234');
    expect(both?.said).toContain('GitHub answered 502');
    expect([...host.querySelectorAll('dt')].filter((dt) => dt.textContent === 'Main of Firn-wf')).toHaveLength(1);
  });
});

describe('the System view, where main holds commits that came in outside the flow', () => {
  it('shows the tiles of the commits, of the merges main does not hold and of the commits not by the identity, and the list each unfolds inside the window across', async () => {
    const long = 'Fix the thing that was broken by the change before it, and say it at length so that it is cut at the edge of its column. '.repeat(8);
    const outside: SystemSource = {
      ...FIXTURES,
      loadSystem: async (weeks) => ({
        ...fixtureSystem(weeks),
        outsideMain: [
          {
            project: 'Firn-wf',
            since: Date.now() - 86_400_000,
            untold: [],
            commits: [
              { sha: 'a1b2c3d4e5f60718293a4b5c6d7e8f9012345678', time: Date.now() - 60_000, author: 'Ada', subject: long, pulls: [] },
            ],
            unreachable: [{ work: 5, item: 105, at: Date.now() - 120_000, pull: 44, by: 'outside', why: 'done in a session' }],
            notBy: [
              {
                sha: 'c1b2c3d4e5f60718293a4b5c6d7e8f9012345678',
                time: Date.now() - 180_000,
                author: 'Ada Lovelace-Byron <ada.lovelace-byron@analytical-engine.example.org>',
                committer: 'GitHub <noreply@github.com>',
                subject: long,
              },
            ],
          },
        ],
      }),
    };
    const host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <SourceContext.Provider value={WORKS}>
          <SystemSourceContext.Provider value={outside}>
            <SystemView period="week" />
          </SystemSourceContext.Provider>
        </SourceContext.Provider>,
      ),
    );
    unmount = () => flushSync(() => root.unmount());
    const seen = (e: Element | null | undefined) => {
      if (!(e instanceof HTMLElement)) return false;
      const at = e.getBoundingClientRect();
      return at.width > 0 && at.height > 0 && e.checkVisibility({ checkVisibilityCSS: true }) && at.left >= 0 && at.right <= window.innerWidth;
    };
    const tile = (label: string) =>
      [...host.querySelectorAll('.tile')].find((t) => t.querySelector('.label')?.textContent === label);
    const listed = () =>
      [...host.querySelectorAll('section.panel-part')]
        .find((part) => part.querySelector('.panel-part-label')?.textContent?.startsWith('Produced'))
        ?.querySelector('table.view-table');
    const produced = () => host.querySelector<HTMLButtonElement>('.system-jumps button[title="Go to Produced"]');
    await expect.poll(() => !!produced()).toBe(true);
    flushSync(() => produced()!.click());
    await expect.poll(() => seen(tile('Commits outside the flow'))).toBe(true);
    expect(seen(tile('Merges not on main'))).toBe(true);
    flushSync(() => (tile('Commits outside the flow') as HTMLElement).click());
    await expect.poll(() => seen(listed())).toBe(true);
    expect(listed()?.textContent).toContain('Ada');
    flushSync(() => (tile('Merges not on main') as HTMLElement).click());
    await expect.poll(() => listed()?.textContent?.includes('W5')).toBe(true);
    expect(seen(listed())).toBe(true);
    expect(seen(tile('Commits not by the identity'))).toBe(true);
    flushSync(() => (tile('Commits not by the identity') as HTMLElement).click());
    await expect.poll(() => listed()?.textContent?.includes('noreply@github.com')).toBe(true);
    expect(seen(listed())).toBe(true);
  });
});
