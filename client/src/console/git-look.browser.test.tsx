// The item window's account of what a work changed, where the engine's look at git failed, in a real browser (Chromium):
// the reason stands in the red small line of a refusal in the place of git's account, and is seen in the window: the line
// has a size, is not hidden by the style, and lies inside the window across. A stand-in for the browser has no layout, so
// only here can a line left out of what is drawn, or cut at the window's edge, be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, SourceContext } from '../works/source';
import type { Item, WorkPage } from '../works-api';
import { FLOW, fixtureItems } from './fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

/// The window of an item whose look at git failed, or did not, or has not ended, drawn as the console draws it, on its
/// Work tab.
function draw(lookFailed: string | null, lookPending = false): HTMLElement {
  const i = fixtureItems().items.find((x) => x.number === 2) as Item;
  const item: Item = { ...i, work: { ...i.work, changed: null, lookFailed, lookPending } };
  const page: WorkPage = {
    summary: item.work,
    title: item.title,
    level: item.level,
    project: item.project,
    record: 1,
    dependencies: { on: [], by: [] },
    outline: outlineOf(FLOW),
    flow: FLOW,
    cells: [],
    blocks: [],
    steps: [],
    speaking: [],
  };
  const host = document.createElement('div');
  host.className = 'console';
  document.body.append(host);
  const root = createRoot(host);
  flushSync(() =>
    root.render(
      <SourceContext.Provider value={FIXTURES}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={async () => null}
            loadTalk={async (n) => talkOf(n, '', null, [])}
            sayInTalk={async () => null}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  unmount = () => flushSync(() => root.unmount());
  const work = [...host.querySelectorAll('button')].find((b) => b.textContent === 'Work');
  if (work === undefined) throw new Error('the window has no Work tab');
  flushSync(() => work.click());
  return host;
}

/// What the lines of a refusal say, and whether each is seen where it stands.
const refusals = (host: HTMLElement) =>
  [...host.querySelectorAll<HTMLElement>('.failed.small')].map((line) => {
    const at = line.getBoundingClientRect();
    return {
      said: line.textContent?.replace(/\s+/g, ' ').trim(),
      shown:
        at.width > 0 &&
        at.height > 0 &&
        line.checkVisibility({ checkVisibilityCSS: true }) &&
        at.left >= 0 &&
        at.right <= window.innerWidth,
    };
  });

describe("the item window's account of what a work changed, where the look at git failed", () => {
  it('says why in the look of a refusal, seen in the window, and says nothing where the look did not fail', () => {
    expect(refusals(draw('git is not there'))).toEqual([
      { said: "git's account of this work cannot be read: git is not there", shown: true },
    ]);
    unmount?.();
    document.body.innerHTML = '';
    expect(refusals(draw(null))).toEqual([]);
  });

  // Fails where a look not ended leaves the window with no word of it, as a work that changed nothing, and where a
  // work that changed nothing is said to be still read.
  it('says that git is still being read, seen in the window, while the first look has not ended, and not after', () => {
    const pending = (host: HTMLElement) =>
      [...host.querySelectorAll<HTMLElement>('p.muted.small')].filter(
        (p) => p.textContent === 'Still reading from git what this work changed',
      );
    expect(pending(draw(null, true)).map((line) => line.getBoundingClientRect().height > 0)).toEqual([true]);
    unmount?.();
    document.body.innerHTML = '';
    expect(pending(draw(null))).toEqual([]);
  });
});
