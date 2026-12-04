// The replies of the cells that the owner has not read, in a real browser (Chromium), where layout and the page's
// visibility are the browser's own: m and M walk the items by the messages not read in them and bring a reply into view
// of the item's window; a reply stays unread however long it stands in full view of the window, and a press on its mark
// is what reads it, told to the engine as a mark of that reply.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { outlineOf } from '../testing';
import type { Block, Flow } from '../api';
import type { Act, Changed, Region } from '../works-api';
import { FLOW, fixtureSource } from './fixtures';
import { ConsolePage } from './index';
import type { Source } from './source';

/// The research's own words, which the engine's source of the owner's words writes and the research writes too.
const SPOKEN: Flow = {
  ...FLOW,
  cells: FLOW.cells.map((c) => (c.id === 'research' ? { ...c, outputs: [...c.outputs, 'research_words'] } : c)),
  blocks: [
    ...FLOW.blocks,
    {
      name: 'research_words',
      values: null,
      default: null,
      what: null,
      writtenBy: { cells: ['research'], people: false, note: false, outside: 'words' },
      readBy: { cells: ['research'], conditions: [], tests: [], shown: false },
    } satisfies Block,
  ],
};

/// How many replies each item has, by its number: the first longer than the window, and the last, where there is a
/// second, short, so that the end of the first and the whole of the last stand in view of the window together.
const REPLIES: Record<number, number> = { 1: 2, 7: 1 };
const LONG = Array.from({ length: 120 }, (_, i) => `Paragraph ${i + 1} of a reply that is longer than the window.`).join('\n\n');
const CONTENT = (number: number): string => (number === 1 ? 'Please check the plan.' : number === 2 ? LONG : 'A short reply.');

/// The place the page saw, which the made-up work says as its latest.
const SEEN = 99;

/// The made-up items with replies of the research's cell, which the owner reads one reply at a time: what they have
/// marked is kept, the unread messages of the items follow it, and each act is kept for the test to see.
function repliesSource(): { source: Source; acts: [number, Act][] } {
  const base = fixtureSource();
  const read = new Set<string>();
  const acts: [number, Act][] = [];
  const listeners = new Set<(c: Changed) => void>();
  const itemOf = new Map<number, number>();
  /// The versions of the research's words in the work of an item: the owner's words, then its replies.
  const versionsOf = (work: number) => {
    const n = REPLIES[itemOf.get(work) ?? 0] ?? 0;
    return Array.from({ length: n === 0 ? 0 : n + 1 }, (_, k) => ({
      at: 10 + k,
      number: k + 1,
      time: Date.now() - 1000 * (n + 1 - k),
      by: k === 0 ? ({ kind: 'owner' } as const) : ({ kind: 'run', run: 3, cell: 'research' } as const),
      meaning: k + 1,
      value: null,
      saidTo: null,
      chars: 20,
      empty: false,
      reply: k > 0,
      read: read.has(`${work}/${k + 1}`),
    }));
  };
  const told = (work: number) => {
    const changed: Changed = { works: [work], items: true, copies: false, accounts: false, observations: false };
    window.setTimeout(() => listeners.forEach((on) => on(changed)), 0);
  };
  const source: Source = {
    ...base,
    items: {
      loadItems: async (since) => {
        const items = await base.items.loadItems(since);
        for (const i of items.items) itemOf.set(i.work.number, i.number);
        return {
          ...items,
          items: items.items.map((i) => ({
            ...i,
            work: {
              ...i.work,
              followed: true,
              seen: SEEN,
              news: [],
              unreadMessages: versionsOf(i.work.number)
                .filter((v) => v.reply && !v.read)
                .map((v): Region => ({ kind: 'reply', block: 'research_words', at: v.at, version: v.number })),
            },
          })),
        };
      },
      changes: (onChanged, onOpened) => {
        listeners.add(onChanged);
        const stop = base.items.changes(onChanged, onOpened);
        return () => {
          listeners.delete(onChanged);
          stop();
        };
      },
    },
    loadWork: async (work) => {
      const page = await base.loadWork(work);
      return { ...page, flow: SPOKEN, outline: outlineOf(SPOKEN), blocks: [{ name: 'research_words', versions: versionsOf(work) }] };
    },
    loadVersion: (_work, block, number) => Promise.resolve({ block, number, content: CONTENT(number) }),
    act: (work, what) => {
      acts.push([work, what]);
      if (what.kind !== 'mark') return base.act(work, what);
      const marked = versionsOf(work).find((v) => what.of.kind === 'reply' && v.at === what.of.at);
      if (marked !== undefined) {
        if (what.read) read.add(`${work}/${marked.number}`);
        else read.delete(`${work}/${marked.number}`);
      }
      told(work);
      return Promise.resolve(null);
    },
  };
  return { source, acts };
}

describe('the replies the owner has not read, in the console', () => {
  let container: HTMLDivElement;
  let unmount: () => void;
  let acts: [number, Act][];
  beforeEach(() => {
    localStorage.clear();
    window.location.hash = '';
    container = document.createElement('div');
    container.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(container);
    delete (window as { consoleScene?: unknown }).consoleScene;
    const made = repliesSource();
    acts = made.acts;
    const root = createRoot(container);
    root.render(<ConsolePage source={made.source} />);
    unmount = () => root.unmount();
  });
  afterEach(() => {
    unmount();
    container.remove();
    localStorage.clear();
    window.location.hash = '';
  });

  const key = (k: string) =>
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
  const inAddress = () => Number(/#\/console\/items\/(\d+)/.exec(window.location.hash)?.[1] ?? Number.NaN);
  /// What scrolls the item's window on the console.
  const pane = () => container.querySelector<HTMLElement>('.cw-inner');
  const replies = () => [...container.querySelectorAll<HTMLElement>('.cw-message[data-reply]')];
  const unread = () => replies().filter((r) => r.hasAttribute('data-unread'));
  /// How far the top of a reply is below the top of the window's pane.
  const below = (el: HTMLElement) => el.getBoundingClientRect().top - (pane()?.getBoundingClientRect().top ?? 0);
  const drawn = () =>
    expect.poll(() => (window as { consoleScene?: { stats: { items: number } } }).consoleScene?.stats.items ?? 0).toBeGreaterThan(0);
  const sleep = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));
  /// Whether a reply is whole within the window's pane: the stand in view that once began the second a reply had to.
  const whole = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    const p = (pane() as HTMLElement).getBoundingClientRect();
    return r.top >= p.top - 1 && r.bottom <= p.bottom + 1;
  };
  /// Whether the end of a reply taller than the pane is within it: the other stand in view that once counted.
  const endInView = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    const p = (pane() as HTMLElement).getBoundingClientRect();
    return r.bottom <= p.bottom + 1 && r.bottom > p.top + 1;
  };
  /// The window's size changes while a reply stands in view: a page that watches where its replies stand is made to look
  /// again, which nothing else does once the replies are drawn and the pane has stopped moving.
  const looked = () => window.dispatchEvent(new Event('resize'));
  /// How long a reply stands in view, once it does, with the page seen: twice the second a reply once had to. The page's
  /// timers run late in the browser: a read by a reply's being in view, a second's timer and the send after it, came 1.2
  /// seconds or more after the reply stood in view, so a wait just past the second would not find it.
  const LONG_IN_VIEW_MS = 2000;

  it('does not read a reply for its standing in view, however long, and reads each reply by a press on its mark, told as a mark of that reply', async () => {
    await drawn();
    // m goes to the first item with replies not read and brings its first into view.
    key('m');
    await expect.poll(inAddress).toBe(1);
    await expect.poll(() => replies().length).toBe(2);
    await expect.poll(() => unread().length).toBe(2);
    // The first reply is longer than the window, and brought to its top.
    await expect.poll(() => Math.abs(below(unread()[0]))).toBeLessThan(4);
    // m goes on to the second, which is short, and brings it into view; with the window then read on to its end, the end
    // of the first and the whole of the second stand in view together. The page being seen, both stay unread for as long
    // as they are in view, and nothing is told to the engine.
    key('m');
    await expect.poll(() => whole(unread()[1])).toBe(true);
    (pane() as HTMLElement).scrollTop = (pane() as HTMLElement).scrollHeight;
    await expect.poll(() => endInView(unread()[0]) && whole(unread()[1])).toBe(true);
    looked();
    await sleep(LONG_IN_VIEW_MS);
    expect(unread()).toHaveLength(2);
    expect(acts).toEqual([]);
    // A press on the mark of each reply reads it, and the engine is told each mark; r reads nothing.
    key('r');
    expect(acts).toEqual([]);
    const [first, second] = unread();
    first.querySelector<HTMLButtonElement>('button.cw-read')?.click();
    await expect.poll(() => unread().length, { timeout: 10_000 }).toBe(1);
    second.querySelector<HTMLButtonElement>('button.cw-read')?.click();
    await expect.poll(() => unread().length, { timeout: 10_000 }).toBe(0);
    expect(acts).toEqual([
      [expect.any(Number), { kind: 'mark', of: { kind: 'reply', block: 'research_words', at: 11 }, read: true }],
      [expect.any(Number), { kind: 'mark', of: { kind: 'reply', block: 'research_words', at: 12 }, read: true }],
    ]);
    // With nothing left in this item, m goes on to the next item that has a reply not read.
    key('m');
    await expect.poll(inAddress).toBe(7);
  });

  it('walks back with M from the last item with a reply not read, to the last reply of the item before, round from the first to the last', async () => {
    await drawn();
    // With nothing selected, M goes to the last item with replies not read, and its last.
    key('M');
    await expect.poll(inAddress).toBe(7);
    await expect.poll(() => replies().length).toBe(1);
    // Item 7 has no reply before it, so M goes to the item before, at its last reply, the short one, brought into view
    // from the top of the long one before it.
    key('M');
    await expect.poll(inAddress).toBe(1);
    await expect.poll(() => replies().length).toBe(2);
    await expect.poll(() => whole(replies()[1])).toBe(true);
  });
});
