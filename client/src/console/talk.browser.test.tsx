// The talk with the architect read a page at a time, in a real browser (Chromium): a press on the button above the
// oldest message drawn draws the page before it above it, and the message the owner was reading stays where it stood
// on the screen (principle owner-keeps-their-place); and a message of the architect `m` reads back to is brought into
// view after that. Where things stand on the screen is a browser's to say: a stand-in for the browser lays nothing out.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import { outlineOf } from '../testing';
import { FIXTURES, SourceContext } from '../works/source';
import { PART_WORDS } from '../works/words';
import { TALK_PAGE, type Item, type TalkMessage, type WorkPage } from '../works-api';
import { FLOW, fixtureItems } from './fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf, talkPageOf } from './talk';

let unmount: (() => void) | undefined;
afterEach(() => {
  unmount?.();
  unmount = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

/// A talk of this many messages, the owner's odd and the architect's even, each of a few lines, each having read the one
/// before it.
const long = (count: number): TalkMessage[] =>
  Array.from({ length: count }, (_, i) => ({
    n: i + 1,
    at: Date.now() - (count - i) * 60_000,
    from: i % 2 === 0 ? ('owner' as const) : ('architect' as const),
    after: i,
    text: `Message ${i + 1}.\n\nA second paragraph, so that each message takes some room on the screen.`,
    answered: false,
  }));

/// The window of an item with a talk of `count` messages, drawn as the console draws it in a panel of a fixed height that
/// scrolls it; the owner follows the item and has not read the architect's messages `unread`, and `m` asks for the
/// first of the item's unread messages where `walk`.
function draw(count: number, unread: number[] = [], walk = false): HTMLElement {
  const i = fixtureItems().items.find((x) => x.number === 2) as Item;
  const item: Item = {
    ...i,
    work: {
      ...i.work,
      talked: count,
      followed: true,
      news: [],
      unreadMessages: unread.map((n) => ({ kind: 'talk' as const, n })),
    },
  };
  const page: WorkPage = {
    summary: item.work,
    title: item.title,
    level: item.level,
    project: item.project,
    history: item.history,
    dependencies: { on: [], by: [] },
    outline: { ...outlineOf(FLOW), card: [] },
    flow: FLOW,
    cells: [],
    blocks: [],
    steps: [],
    speaking: [],
  };
  const host = document.createElement('div');
  host.className = 'console';
  host.style.height = '600px';
  host.style.overflowY = 'auto';
  document.body.append(host);
  const root = createRoot(host);
  const talk = talkOf(item.number, item.title, item.project, long(count));
  flushSync(() =>
    root.render(
      <SourceContext.Provider value={FIXTURES}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={async () => null}
            loadTalk={async (_, asked) => talkPageOf(talk, asked)}
            sayInTalk={async () => null}
            onTitle={() => undefined}
            area={walk ? { way: 1, begin: true, seq: 1 } : undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  unmount = () => flushSync(() => root.unmount());
  return host;
}

/// The message of the talk of this number, where it is drawn.
const message = (host: HTMLElement, n: number) => host.querySelector<HTMLElement>(`[data-talk="${n}"]`);

/// Whether the element stands whole in what scrolls it, the nearest ancestor whose content is taller than it.
function inView(el: HTMLElement): boolean {
  let up = el.parentElement;
  while (up !== null) {
    const flow = getComputedStyle(up).overflowY;
    if ((flow === 'auto' || flow === 'scroll') && up.scrollHeight > up.clientHeight) break;
    up = up.parentElement;
  }
  const at = el.getBoundingClientRect();
  const view = up === null ? { top: 0, bottom: window.innerHeight } : up.getBoundingClientRect();
  return at.top >= view.top - 1 && at.bottom <= view.bottom + 1;
}

describe('the talk with the architect read a page at a time', () => {
  it('draws the page before the oldest message above it at a press, the message the owner read standing where it stood', async () => {
    const host = draw(30);
    await expect.poll(() => message(host, 23)).not.toBeNull();
    expect(message(host, 22)).toBeNull();
    // The owner reads the oldest message drawn, half way down the panel.
    const oldest = message(host, 23) as HTMLElement;
    oldest.scrollIntoView({ block: 'center' });
    const top = oldest.getBoundingClientRect().top;
    const earlier = [...host.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(TALK_PAGE));
    if (earlier === undefined) throw new Error('no button reads the page before');
    earlier.click();
    await expect.poll(() => message(host, 15)).not.toBeNull();
    // The page before is drawn above it, and pushed nothing the owner was reading down the screen, but for less than a
    // pixel the scroll cannot take.
    await expect.poll(() => Math.abs(oldest.getBoundingClientRect().top - top)).toBeLessThanOrEqual(1);
    expect((message(host, 22) as HTMLElement).getBoundingClientRect().bottom).toBeLessThanOrEqual(
      oldest.getBoundingClientRect().top + 1,
    );
  });

  it('brings a message of the architect the owner has not read into view as m reads back to it, after the place is kept', async () => {
    const host = draw(30, [4], true);
    await expect.poll(() => message(host, 4)).not.toBeNull();
    await expect.poll(() => inView(message(host, 4) as HTMLElement)).toBe(true);
    // The pages before the latest were read down to it, and no further.
    expect(message(host, 3)).toBeNull();
  });
});
