import type { CellNow } from '../works-api';
import type { Shown } from './items';

// A made-up tree of items for trying the console's drawing at scale: shallow and wide, as a project's items are, a few
// roots and at most ten items side by side under any one. The same count always gives the same tree. From the browser's
// console, `consoleScene.show(consoleFake(2000))` draws one.
//
// The made-up items that show every state the drawing has are in `fixtures.ts`, made as the interface gives items.

export type FakeItem = {
  id: number;
  title: string;
  /// One of a few states, so that the drawing shows the colours it will show.
  state: 'working' | 'waiting' | 'new' | 'done';
  children: FakeItem[];
};

/// Words the titles are made of, of the length real titles have.
const WORDS = [
  'Add a setting for the page size',
  'Fix a slow query',
  'Keep the last ten results',
  'Merge two lists of a kind',
  'Make a long task resumable',
  'Hand a long task to a new worker',
  'Record errors found after a release',
  'Measure what builds and tests cost',
  'Install without stopping the service',
  'Warn when a number passes its limit',
  'Gather the measures of each part',
  'Watch for anomalies and settle them',
  'Count the waits for a free slot',
  'Open pages fast',
  'Undo the slowdown of a new index',
  'Show a read-only view',
  'Add prices and time zones',
  'Review each finished task',
  'Try a second version of a step',
  'Fix a guard',
];

const STATES: FakeItem['state'][] = ['working', 'waiting', 'new', 'new', 'done', 'done', 'done'];

/// A tree of `count` items as uneven as real ones: shallow and wide, at most seven levels and ten items under any
/// one, but grown by chance where it has grown before, so that a few branches take most of the items while others
/// stay small, and leaves come at every depth.
export function fakeTree(count: number): FakeItem[] {
  let seed = 7;
  const rand = () => {
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return seed / 2147483648;
  };
  type Grown = { item: FakeItem; depth: number; parent: Grown | null; under: Grown[] };
  const all: Grown[] = [];
  const make = (depth: number, parent: Grown | null): Grown => {
    const item: FakeItem = {
      id: all.length + 1,
      title: WORDS[Math.floor(rand() * WORDS.length)],
      state: STATES[Math.floor(rand() * STATES.length)],
      children: [],
    };
    const g: Grown = { item, depth, parent, under: [] };
    all.push(g);
    if (parent !== null) {
      parent.item.children.push(item);
      parent.under.push(g);
    }
    return g;
  };
  const roots = [make(0, null), make(0, null), make(0, null), make(0, null)];
  while (all.length < count) {
    // An item picked at random, or half the time the item above it: an item with many under it is picked through
    // them, so the more it has the more it gets. One with ten under it hands the new item down to one of them; one too
    // deep hands it up.
    let at: Grown | null = all[Math.floor(rand() * all.length)];
    if (rand() < 0.5 && at.parent !== null) at = at.parent;
    while (at !== null && at.depth >= 6) at = at.parent;
    while (at !== null && at.item.children.length >= 10) {
      const below = at.under.filter((g) => g.depth < 6 && g.item.children.length < 10);
      at = below.length > 0 ? below[Math.floor(rand() * below.length)] : null;
    }
    if (at !== null) make(at.depth + 1, at);
  }
  return roots.map((r) => r.item);
}


/// The made-up tree as the console shows items, for trying the drawing at scale from the browser's console.
export function fakeShown(count: number): Shown[] {
  const cells = ['research', 'deep_research', 'implement', 'test', 'judge', 'merge'];
  // A made-up item running, waiting for the owner, or with no work, by its made-up state; its work started an hour ago.
  const work = (i: FakeItem): Shown['work'] =>
    i.state === 'done' || i.state === 'new'
      ? null
      : {
          number: i.id,
          now:
            i.state === 'working'
              ? { kind: 'round', cell: 'implement', run: 1, round: 2, since: Date.now() - 60000 }
              : {
                  kind: 'waits',
                  at: 'implement',
                  on: [{ kind: 'halt', halt: 1, who: 'owner', what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } } }],
                },
          state: i.state === 'working' ? 'running' : 'owner',
          paused: null,
          waits: i.state === 'working' ? [] : [{ key: 'limit', why: '?', ends: { kind: 'goOn', halt: 1 } }],
          bar: 'mmmtt..mmm',
          sentBack: i.id % 13 === 0 ? 2 : 0,
          cells: cells.map(
            (cell, k): CellNow => ({
              cell,
              state: k < 2 ? 'done' : k === 2 ? (i.state === 'working' ? 'running' : 'resting') : 'notYet',
              finished: k < 2 ? 1 : 0,
              record: null,
              open: null,
            }),
          ),
          from: Date.now() - 3600000,
          usdMicros: 1_250_000,
          last: Date.now(),
          level: '2',
          raise: i.id % 5 === 0 ? 1 : 0,
          cellLevel: i.id % 5 === 0 ? '3' : '2',
          held: null,
          lines: i.id % 3 === 0 ? { added: 210, removed: 40, files: 4 } : null,
        };
  const shown = (i: FakeItem): Shown => ({
    id: i.id,
    title: i.title,
    standing: i.state === 'done' ? 'done' : 'open',
    unread: i.id % 11 === 0 ? 1 : 0,
    followed: i.id % 13 === 0,
    held: i.id % 17 === 0,
    asks: i.state === 'waiting' ? 1 : 0,
    ahead: 0,
    deliver: false,
    underWay: i.state === 'working' || i.state === 'waiting',
    shadow: false,
    stands: ((made) => (made === null ? null : { item: i.id, ...made }))(work(i)),
    work: work(i),
    children: i.children.map(shown),
  });
  return fakeTree(count).map(shown);
}
