// The works list and the observations list where the installation's projects cannot be read, in a real browser
// (Chromium): each says so, with the reason, in the red line of a read that failed, above the list it draws all the
// same, which only a browser's layout shows as seen and not left out of the page.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/works.css';

import type { ReactNode } from 'react';
import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { fixtureObservations } from '../observations/fixtures';
import { ObservationsView } from '../observations/ObservationsView';
import { fixtureCopies, fixtureItems } from './fixtures';
import { type Source, SourceContext } from './source';
import { WorksList } from './WorksList';

const never = () => Promise.reject(new Error('not read here'));

/// A source of the works whose projects cannot be read.
const source: Source = {
  loadCopies: async () => fixtureCopies(),
  loadItems: async () => fixtureItems(),
  loadProjects: () => Promise.reject(new Error('/api/v1/projects answered 500')),
  loadWork: never,
  loadVersion: never,
  loadRound: never,
  loadTold: never,
  loadDoing: never,
  followDoing: () => () => undefined,
  loadChanges: never,
  loadDiff: never,
  loadSystem: never,
  loadHalt: never,
  loadTalk: never,
  sayInTalk: never,
  act: async () => null,
  changes: () => () => undefined,
};

const SAID =
  "The page could not read the installation's projects: /api/v1/projects answered 500. A project with no item yet is not listed.";

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

/// Draws the view in the page's own frame.
function draw(view: ReactNode): HTMLElement {
  const host = document.createElement('div');
  document.body.append(host);
  const root = createRoot(host);
  flushSync(() =>
    root.render(
      <div className="page">
        <div className="view">
          <SourceContext.Provider value={source}>
            <ItemTitlesProvider items={null}>{view}</ItemTitlesProvider>
          </SourceContext.Provider>
        </div>
      </div>,
    ),
  );
  unmount = () => flushSync(() => root.unmount());
  return host;
}

/// What the line says, and whether it is seen: it has a size in the browser and lies inside its view.
const seen = (host: HTMLElement) => {
  const line = host.querySelector('.read-failed');
  if (line === null) return null;
  const at = line.getBoundingClientRect();
  return {
    said: line.textContent?.replace(/\s+/g, ' ').trim(),
    shown: at.width > 0 && at.height > 0 && at.top >= 0 && at.bottom <= window.innerHeight,
  };
};

describe("the lists that group by project, where the installation's projects cannot be read", () => {
  it('says so, and why, in the works list, which is drawn all the same', async () => {
    const host = draw(<WorksList />);
    await expect.poll(() => seen(host)).toEqual({ said: SAID, shown: true });
    expect(host.querySelectorAll('tbody tr.work-row').length).toBeGreaterThan(0);
  });

  it('says so, and why, in the observations list, which is drawn all the same', async () => {
    const host = draw(<ObservationsView source={{ load: async () => fixtureObservations() }} />);
    await expect.poll(() => seen(host)).toEqual({ said: SAID, shown: true });
    expect(host.querySelectorAll('.observation').length).toBeGreaterThan(0);
  });
});
