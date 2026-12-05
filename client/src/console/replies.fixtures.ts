// Made-up items whose research has said replies the owner has not read, for the tests that draw the console in a real
// browser: the first reply of an item is longer than the item's window, so that the window scrolls.

import { outlineOf } from '../testing';
import type { Block, Flow } from '../api';
import type { Act, Changed, Region } from '../works-api';
import { FLOW, fixtureSource } from './fixtures';
import type { Source } from './source';

/// The research's own words, which the engine's source of the owner's words writes and the research writes too.
export const SPOKEN: Flow = {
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
export const REPLIES: Record<number, number> = { 1: 2, 7: 1 };
const LONG = Array.from({ length: 120 }, (_, i) => `Paragraph ${i + 1} of a reply that is longer than the window.`).join('\n\n');
const CONTENT = (number: number): string => (number === 1 ? 'Please check the plan.' : number === 2 ? LONG : 'A short reply.');

/// The place the page saw, which the made-up work says as its latest.
export const SEEN = 99;

/// The made-up items with replies of the research's cell, which the owner reads one reply at a time: what they have
/// marked is kept, the unread messages of the items follow it, and each act is kept for the test to see.
export function repliesSource(): { source: Source; acts: [number, Act][] } {
  const base = fixtureSource();
  const read = new Set<string>();
  const acts: [number, Act][] = [];
  const listeners = new Set<(c: Changed) => void>();
  const itemOf = new Map<number, number>();
  /// The versions of the research's words in the work of an item: the owner's words, then its replies.
  const versionsOf = (work: number) => {
    // default: a work of no item the fixture has read, and an item with no replies listed, have no replies.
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
