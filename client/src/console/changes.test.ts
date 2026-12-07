// What the item's window reads of an item's record and what it holds (`changes.ts`), on pages as the engine gives them
// (`works/record.ts`): the latest page as the section opens; nothing where the record did not grow; as it grows, the
// latest entries again, as many as are held and were made since, so that what is held stays; the page before the
// oldest held at a press, dropped where what was held was replaced; and entries made at one time never split between two
// pages.

import { describe, expect, it } from 'vitest';

import { type Item, RECORD_MOST, RECORD_PAGE, type Step } from '../works-api';
import { recordPartOf } from '../works/record';
import { type ChangesHeld, nextChangesRead, tookChanges } from './changes';

/// An item added at the time 0 with `count` changes, the n-th at the time 10 n, retitling it.
const changed = (count: number): Pick<Item, 'added' | 'history'> => ({
  added: 0,
  history: {
    first: { title: 'First', level: '2', dependsOn: [] },
    changes: Array.from({ length: count }, (_, i) => ({
      time: 10 * (i + 1),
      why: null,
      what: { kind: 'title' as const, title: `First, ${i + 1}` },
    })),
  },
});

/// The keys of the rows held, newest first.
const keys = (held: ChangesHeld) => held.rows.map((r) => r.key);

/// The words held once the latest page of the record of `count` changes is read as the section opens.
const opened = (count: number): ChangesHeld => {
  const asked = nextChangesRead(null, 7, null);
  if (asked === null) throw new Error('nothing held reads the latest page');
  return tookChanges(null, 7, recordPartOf(changed(count), [], asked), asked);
};

describe("a page of an item's record, as the engine gives it", () => {
  it('holds the latest entries before the time asked for, and every other made at the time of the oldest of them', () => {
    const steps: Step[] = [
      { kind: 'resumed', at: 4, time: 30, actor: 'Owner', why: null },
      { kind: 'paused', at: 5, time: 30, by: 'owner', why: null, actor: 'Owner' },
      { kind: 'paused', at: 6, time: 40, by: 'engine', why: 'A limit.', actor: null },
    ];
    const part = recordPartOf(changed(5), steps, { count: 3 });
    // The latest three are the fifth change, at 50, the fourth, at 40, and the pause at 30; the change and the letting
    // on made at 30 as well come with them. The engine's pause is no entry.
    expect([part.changes.map((c) => c.number), part.steps.map((s) => s.at)]).toEqual([[3, 4, 5], [4, 5]]);
    expect([part.entries, part.earlier]).toEqual([8, { before: 30, entries: 3 }]);
    const before = recordPartOf(changed(5), steps, { before: 30, count: 3 });
    expect([before.added, before.changes.map((c) => c.number), before.earlier]).toEqual([0, [1, 2], null]);
  });

  it('leaves out the pause a reopen makes in the moment of it, which is the reopen’s', () => {
    const steps: Step[] = [
      { kind: 'reopened', at: 8, time: 30, why: 'Wanted after all.', actor: 'Owner' },
      { kind: 'paused', at: 9, time: 30, by: 'owner', why: null, actor: 'Owner' },
    ];
    expect(recordPartOf(changed(0), steps).steps.map((s) => s.kind)).toEqual(['reopened']);
  });
});

describe("the window's reads of an item's record", () => {
  it('reads the latest page as the section opens, and nothing more while the record holds as many', () => {
    expect(nextChangesRead(null, 7, 30)).toEqual({ count: RECORD_PAGE });
    const held = opened(30);
    expect(keys(held)).toEqual(Array.from({ length: 10 }, (_, i) => `change ${30 - i}`));
    // The record holds the adding and thirty changes.
    expect(nextChangesRead(held, 7, 31)).toBeNull();
    expect(nextChangesRead(held, 7, null)).toBeNull();
    expect(nextChangesRead(held, 7, 32)).toEqual({ count: 11 });
    expect(nextChangesRead(held, 7, 34)).toEqual({ count: 13 });
    expect(nextChangesRead(held, 8, 31)).toEqual({ count: RECORD_PAGE });
    expect(nextChangesRead(held, 7, 31 + RECORD_MOST)).toEqual({ count: RECORD_PAGE });
  });

  it('adds the page before the oldest held under it at a press, and drops one asked before what was replaced', () => {
    const held = opened(30);
    const asked = { before: 210, count: RECORD_PAGE };
    const earlier = tookChanges(held, 7, recordPartOf(changed(30), [], asked), asked);
    expect(keys(earlier)).toEqual(Array.from({ length: 20 }, (_, i) => `change ${30 - i}`));
    expect([earlier.held, earlier.earlier]).toEqual([20, { before: 110, entries: 11 }]);
    // The record grew by two: the latest twenty-two are read, so that what is held stays and the new come above it.
    const grown = nextChangesRead(earlier, 7, 33);
    expect(grown).toEqual({ count: 22 });
    const again = tookChanges(earlier, 7, recordPartOf(changed(32), [], grown ?? {}), grown ?? {});
    expect(keys(again).slice(0, 3)).toEqual(['change 32', 'change 31', 'change 30']);
    expect(keys(again)).toHaveLength(22);
    // A page asked before what was held when the latest replaced it is dropped.
    expect(tookChanges(again, 7, recordPartOf(changed(32), [], asked), asked)).toBe(again);
  });

  it('reaches the adding at the oldest page, and says nothing comes before it', () => {
    let held = opened(25);
    while (held.earlier !== null) {
      const asked = { before: held.earlier.before, count: RECORD_PAGE };
      held = tookChanges(held, 7, recordPartOf(changed(25), [], asked), asked);
    }
    expect(keys(held)).toHaveLength(26);
    expect(keys(held).at(-1)).toBe('added');
    expect(held.held).toBe(26);
  });
});
