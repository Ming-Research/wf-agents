// Made-up items whose architect has written to the owner in their conversations, messages the owner has not read, for
// the tests that draw the console in a real browser: the first such message of an item is longer than the item's
// window, so that the window scrolls, and the item's request is too, so that the window scrolls before its
// conversation is read.

import type { Act, Changed, Region, TalkAsked, Version } from '../works-api';
import { fixtureSource } from './fixtures';
import type { Source } from './source';
import { talkOf, talkPageOf } from './talk';

/// How many messages to the owner each item has, by its number: the first longer than the window, and the last, where
/// there is a second, short, so that the end of the first and the whole of the last stand in view of the window together.
export const REPLIES: Record<number, number> = { 1: 2, 7: 1 };
const LONG = Array.from({ length: 120 }, (_, i) => `Paragraph ${i + 1} of a reply that is longer than the window.`).join('\n\n');
/// The words of the nth message of an item's conversation: the owner's, then the architect's.
const CONTENT = (n: number): string => (n === 1 ? 'Please check the plan.' : n === 2 ? LONG : 'A short reply.');
/// The item's request, which its card shows: longer than the window.
const REQUEST = Array.from({ length: 120 }, (_, i) => `Line ${i + 1} of a request that is longer than the window.`).join('\n\n');

/// The place the page saw, which the made-up work says as its latest.
export const SEEN = 99;

/// The made-up items with messages of the architect to the owner, which the owner reads one message at a time: what
/// they have marked is kept, the unread messages of the items follow it, and each act is kept for the test to see. The
/// items' requests are read once `body` settles, where it is given.
export function repliesSource(body?: Promise<void>): { source: Source; acts: [number, Act][] } {
  const base = fixtureSource();
  const start = Date.now();
  const read = new Set<string>();
  const acts: [number, Act][] = [];
  const listeners = new Set<(c: Changed) => void>();
  const itemOf = new Map<number, number>();
  /// The messages of an item's conversation: the owner's to the architect, then the architect's to the owner.
  const said = (item: number) => {
    // default: an item with no messages listed has none.
    const n = REPLIES[item] ?? 0;
    return Array.from({ length: n === 0 ? 0 : n + 1 }, (_, k) => ({
      n: k + 1,
      at: start - 1000 * (n + 1 - k),
      from: k === 0 ? 'owner' : 'architect',
      to: k === 0 ? 'architect' : 'owner',
      after: k === 0 ? 0 : 1,
      text: CONTENT(k + 1),
    }));
  };
  const unread = (item: number): Region[] =>
    said(item)
      .filter((m) => m.to === 'owner' && !read.has(`${item}/${m.n}`))
      .map((m): Region => ({ kind: 'talk', n: m.n }));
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
              unreadMessages: unread(i.number),
              talked: said(i.number).length,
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
      // default: a work of no item the fixture has read has no messages listed.
      if (said(itemOf.get(work) ?? 0).length === 0) return page;
      const version: Version = {
        at: 5,
        number: 1,
        time: start - 60_000,
        by: { kind: 'owner' },
        meaning: 1,
        value: null,
        saidTo: null,
        chars: REQUEST.length,
        empty: false,
      };
      return { ...page, outline: { ...page.outline, card: ['request'] }, blocks: [{ name: 'request', versions: [version] }] };
    },
    loadVersion: async (work, block, number) => {
      if (block !== 'request') return base.loadVersion(work, block, number);
      await body;
      return { block, number, content: REQUEST };
    },
    loadTalk: async (item: number, asked?: TalkAsked) => {
      if (said(item).length === 0) return base.loadTalk(item, asked);
      const page = await base.loadTalk(item);
      return talkPageOf(talkOf(item, page.title, page.project, said(item)), asked);
    },
    act: (work, what) => {
      acts.push([work, what]);
      if (what.kind !== 'mark') return base.act(work, what);
      // default: a work of no item the fixture has read marks nothing.
      const item = itemOf.get(work) ?? 0;
      if (what.of.kind === 'talk') {
        if (what.read) read.add(`${item}/${what.of.n}`);
        else read.delete(`${item}/${what.of.n}`);
      }
      told(work);
      return Promise.resolve(null);
    },
  };
  return { source, acts };
}
