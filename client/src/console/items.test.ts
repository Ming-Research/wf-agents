import { describe, expect, it } from 'vitest';

import type { CellNow, Item, Items, Now, Region, Summary, Wait } from '../works-api';
import {
  asksOf,
  emptyOf,
  findItems,
  foldable,
  quietFolds,
  NO_PROJECT,
  projectsIn,
  shownTree,
  hasUnread,
  sameUnread,
  STANDINGS,
  type ItemStanding,
  type Shown,
  walkOrder,
  withFollows,
  withUnread,
} from './items';
import { keyed } from '../testing';
import { indexTree } from './tree';

const CELLS = ['plan', 'implement', 'merge'];

/// A work of item `item` doing `now`, its cells as `states` say; its first round begun where a round is under way or a
/// cell has run.
function work(item: number, now: Now, states: CellNow['state'][] = ['notYet', 'notYet', 'notYet']): Summary {
  const begun = now.kind === 'round' || states.some((s) => s !== 'notYet' && s !== 'skipped');
  return keyed({
    from: begun ? 1 : null,
    number: item * 10,
    item,
    flow: 'small',
    added: 0,
    paused: null,
    now,
    cells: CELLS.map((cell, i) => ({
      cell,
      state: states[i],
      finished: states[i] === 'done' ? 1 : 0,
      record: null,
      open: states[i] === 'running' || states[i] === 'resting' ? 1 : null,
    })),
    spent: {
      usdMicros: 1_500_000,
      inputTokens: 0,
      cacheWrittenTokens: 0,
      unsplitTokens: 0,
      cachedTokens: 0,
      outputTokens: 0,
      workingMs: 0,
      rounds: 3,
    },
    last: null,
  });
}

const NOW: Record<'open' | 'done' | 'cancelled', Now> = {
  open: { kind: 'next', cell: 'plan' },
  done: { kind: 'merged', time: 5000 },
  cancelled: { kind: 'cancelled', time: 5000 },
};

function item(number: number, standing: 'open' | 'done' | 'cancelled', dependsOn: number[] = []): Item {
  return {
    number,
    title: `t${number}`,
    level: '2',
    project: 'wf-agents',
    added: 0,
    dependsOn,
    mainDependent: null,
    work: work(number, NOW[standing]),
  };
}

/// The items, each that some item depends on and that the test gave no main dependent marked with the one the tests
/// take for it: the first by number of the items that depend on it. The engine's store keeps the real one.
function marked(data: Items): Items {
  const first = new Map<number, number>();
  for (const i of [...data.items].sort((a, b) => a.number - b.number))
    for (const on of i.dependsOn) if (!first.has(on)) first.set(on, i.number);
  const main = (i: Item) => i.mainDependent ?? first.get(i.number) ?? null;
  return { ...data, items: data.items.map((i) => ({ ...i, mainDependent: main(i) })) };
}

/// The tree `shownTree` makes of the items, marked as `marked` marks them.
function markedTree(
  data: Items,
  shown?: ReadonlySet<ItemStanding>,
  folds?: ReadonlyMap<number, boolean>,
  project?: string,
): Shown[] {
  return shownTree(marked(data), shown, folds, project);
}

/// A tree as lines: each item's number, indented by its depth, a shadow's marked.
const lines = (roots: Shown[], depth = 0): string[] =>
  roots.flatMap((r) => [`${'  '.repeat(depth)}${r.id}${r.shadow ? ' shadow' : ''}`, ...lines(r.children, depth + 1)]);

/// A tree as the console draws it: as `lines`, without what a folded item folds away, the folded item marked with how
/// many stand under it by how they stand.
const drawnLines = (roots: Shown[], depth = 0): string[] =>
  roots.flatMap((r) => {
    const head = `${'  '.repeat(depth)}${r.id}${r.shadow ? ' shadow' : ''}`;
    if (r.fold?.folded !== true) return [head, ...drawnLines(r.children, depth + 1)];
    const under = r.fold.under;
    const counts = STANDINGS.filter((s) => under[s] > 0).map((s) => ` ${s} ${under[s]}`);
    if (under.elsewhere > 0) counts.push(` elsewhere ${under.elsewhere}`);
    return [`${head} folded${counts.join('')}`];
  });

const ALL = new Set(STANDINGS);

describe('the tree the console shows', () => {
  // 1 needs 2 and 3, and 4 needs 3 too, its main dependent 1, the first by number; 3 needs 5, which is cancelled; 6 and
  // 7, both done, are a tree of their own; 8 is done and stands under 4, and 9, still open, under 8; 10 is done and
  // stands under 2, and 4 needs it too.
  const data: Items = {
    items: [
      item(1, 'open', [2, 3]),
      item(2, 'open', [10]),
      item(3, 'open', [5]),
      item(4, 'open', [3, 8, 10]),
      item(5, 'cancelled'),
      item(6, 'done', [7]),
      item(7, 'done'),
      item(8, 'done', [9]),
      item(9, 'open'),
      item(10, 'done'),
    ],
  };

  it('puts each item under its main dependent and a shadow of it under each other, after the items there, and leaves out what is done or cancelled with nothing open under it', () => {
    expect(lines(markedTree(data))).toEqual(['1', '  2', '  3', '4', '  8', '    9', '  3 shadow']);
  });

  // The architect of a project is the work of the project's root item, which depends on the project's deliver items:
  // nothing depends on it, so it stands at the left of the project's tree, and its card counts what its work waits on
  // the owner for as every card does. Fails where the root stands under an item, or where what it waits on the owner
  // for is not counted.
  it("stands a project's root, its architect's item, at the left of the tree over the deliver items, counting what it waits on the owner for", () => {
    const asked: Wait = {
      key: 'answer-follow',
      why: 'P1 waits for your answer.',
      ends: { kind: 'answer', question: 'follow', version: 4 },
    };
    const root = item(90, 'open', [40, 41]);
    const project: Items = {
      items: [{ ...root, work: { ...root.work, waits: [asked] } }, item(40, 'open', [43]), item(41, 'open'), item(43, 'open')],
    };
    const tree = markedTree(project);
    expect(lines(tree)).toEqual(['90', '  40', '    43', '  41']);
    expect(tree[0].asks).toBe(1);
  });

  it('puts an item under the main dependent the store marks, not the first by number, and a shadow under each other', () => {
    // 3 needs 1, and 4 needs 1 and 2: the main dependent of each of 1 and 2 is 4.
    const data: Items = {
      items: [
        { ...item(1, 'open'), mainDependent: 4 },
        { ...item(2, 'open'), mainDependent: 4 },
        item(3, 'open', [1]),
        item(4, 'open', [1, 2]),
      ],
    };
    expect(lines(shownTree(data))).toEqual(['3', '  1 shadow', '4', '  1', '  2']);
  });

  // Reference: decision the-order-is-each-items-order-of-what-it-depends-on: the items under an item and the shadows
  // beside it stand together in its order, the first to be done first, as the engine does them. Fails where they stand
  // by number, or the shadows after the items under it, where the item gives its order.
  it("stands the items under an item and the shadows beside it together in the item's order of what it depends on", () => {
    // 4 needs 1, 2 and 3, in the order 3, 1, 2; 1's main dependent is 5, so 1 stands under 4 as a shadow.
    const data: Items = {
      items: [
        { ...item(1, 'open'), mainDependent: 5 },
        { ...item(2, 'open'), mainDependent: 4 },
        { ...item(3, 'open'), mainDependent: 4 },
        { ...item(4, 'open', [1, 2, 3]), order: [3, 1, 2] },
        item(5, 'open', [1]),
      ],
    };
    expect(lines(shownTree(data))).toEqual(['4', '  3', '  1 shadow', '  2', '5', '  1']);
    // Of an item the engine gives no order of, the items under it by number, then the shadows.
    const unordered: Items = { items: data.items.map((i) => (i.number === 4 ? { ...i, order: undefined } : i)) };
    expect(lines(shownTree(unordered))).toEqual(['4', '  2', '  3', '  1 shadow', '5', '  1']);
  });

  it('puts an item under its open main dependent, not under a cancelled item of a lower number that depends on it', () => {
    // 20 and 22, cancelled, and 29, open, need 51, whose main dependent is 29: 51 stands under 29, and the cancelled
    // items, under which nothing open stands, are left out where only the open items are shown.
    const data: Items = {
      items: [
        item(20, 'cancelled', [51]),
        item(22, 'cancelled', [51]),
        item(29, 'open', [51]),
        { ...item(51, 'open'), mainDependent: 29 },
      ],
    };
    expect(lines(shownTree(data))).toEqual(['29', '  51']);
    expect(lines(shownTree(data, ALL))).toEqual(['20', '  51 shadow', '22', '  51 shadow', '29', '  51']);
  });

  it('indexes the tree by level, each item with its place among its level and the items under it', () => {
    const { tree, items } = indexTree(markedTree(data), (s) => s.children);
    expect(items.map((s) => s.id)).toEqual([1, 2, 3, 4, 8, 9, 3]);
    expect(tree.columns.map((c) => c.map((i) => items[i].id))).toEqual([[1, 4], [2, 3, 8, 3], [9]]);
    expect(Array.from(tree.childStart)).toEqual([0, 0, 0, 2, 0, 0, 1]);
  });

  it('shows the items that stand as one of the kinds ticked, and what stands over them, shadows only of items it shows', () => {
    const shows = (...kinds: ('open' | 'done' | 'cancelled')[]) => lines(markedTree(data, new Set(kinds)));
    expect(shows('open')).toEqual(lines(markedTree(data)));
    expect(shows('done')).toEqual(['1', '  2', '    10', '4', '  8', '  10 shadow', '6', '  7']);
    expect(shows('cancelled')).toEqual(['1', '  3', '    5']);
    expect(shows('open', 'done', 'cancelled')).toEqual([
      '1',
      '  2',
      '    10',
      '  3',
      '    5',
      '4',
      '  8',
      '    9',
      '  3 shadow',
      '  10 shadow',
      '6',
      '  7',
    ]);
    expect(shows()).toEqual([]);
  });

  it("gives a work going on or merged the lines it changed, and an item whose work ended with no round its work's, none where it changed none", () => {
    const changed = (i: Item, added: number, removed: number): Item => ({
      ...i,
      work: { ...i.work, changed: { files: 2, added, removed } },
    });
    // A work that has begun: its first cell runs.
    const going = changed({ ...item(1, 'open'), work: work(1, NOW.open, ['running', 'notYet', 'notYet']) }, 210, 40);
    const merged = changed({ ...item(4, 'done'), work: work(4, NOW.done, ['done', 'done', 'done']) }, 12, 5);
    const [open, done, none, ran] = markedTree(
      { items: [going, changed(item(2, 'done'), 7, 3), changed(item(3, 'done'), 0, 0), merged] },
      new Set(['open', 'done']),
    );
    expect(open.work?.lines).toEqual({ added: 210, removed: 40, files: 2 });
    expect(open.endedLines).toBeNull();
    expect(done.work).toBeNull();
    expect(done.endedLines).toEqual({ added: 7, removed: 3, files: 2 });
    expect(none.endedLines).toBeNull();
    // A merged work that ran draws its second row.
    expect(ran.work?.lines).toEqual({ added: 12, removed: 5, files: 2 });
    expect(ran.work?.cells.map((c) => c.state)).toEqual(['done', 'done', 'done']);
    expect(ran.endedLines).toBeNull();
  });

  it("takes an item's standing from its work: merged is done, cancelled is cancelled, else open", () => {
    const shown = markedTree({ items: [item(8, 'done', [9, 10]), item(9, 'open'), item(10, 'cancelled', [11]), item(11, 'open')] });
    expect(shown.map((s) => [s.id, s.standing])).toEqual([[8, 'done']]);
    expect(shown[0].children.map((s) => [s.id, s.standing])).toEqual([
      [9, 'open'],
      [10, 'cancelled'],
    ]);
  });
});

describe('the projects of the tree', () => {
  /// Item `number`, open, of `project`, depending on `dependsOn`.
  const of = (number: number, project: string | null, dependsOn: number[] = []): Item => ({
    ...item(number, 'open', dependsOn),
    project,
  });

  it('lists the projects the installation names and those of the items, in the order kept, the rest by name, the items of no project last', () => {
    const data: Items = { items: [of(1, 'Halo'), of(2, null), of(3, 'Firn'), of(4, 'wf-agents')] };
    expect(projectsIn(data, [])).toEqual(['Firn', 'Halo', 'wf-agents', NO_PROJECT]);
    // A project named with no item yet is listed as well; a project kept that is gone is not.
    expect(projectsIn(data, ['wf-agents', 'Gone', 'Halo'], ['Snowghost', 'Halo'])).toEqual([
      'wf-agents',
      'Halo',
      'Firn',
      'Snowghost',
      NO_PROJECT,
    ]);
  });

  it("stands an item in its own project's tree, under its main dependent of its own project, and a shadow of it under an item of another project that depends on it", () => {
    // 1 (Halo) depends on 3 (Firn); 2 (Firn) and 1 both depend on 4 (Firn), whose main dependent is 2.
    const data: Items = {
      items: [of(1, 'Halo', [3, 4]), of(2, 'Firn', [4]), of(3, 'Firn'), { ...of(4, 'Firn'), mainDependent: 2 }],
    };
    expect(lines(markedTree(data, ALL, new Map(), 'Halo'))).toEqual(['1', '  3 shadow', '  4 shadow']);
    expect(lines(markedTree(data, ALL, new Map(), 'Firn'))).toEqual(['2', '  4', '3']);
  });

  it("stands an item whose main dependent is of another project at the top of its own project's tree, and a shadow of it under its own project's item that depends on it", () => {
    // 1 (Halo) and 2 (Firn) depend on 3 (Firn), whose main dependent is 1.
    const data: Items = {
      items: [of(1, 'Halo', [3]), of(2, 'Firn', [3]), { ...of(3, 'Firn'), mainDependent: 1 }],
    };
    expect(lines(shownTree(data, ALL, new Map(), 'Firn'))).toEqual(['2', '  3 shadow', '3']);
    expect(lines(shownTree(data, ALL, new Map(), 'Halo'))).toEqual(['1', '  3 shadow']);
  });
});

describe('the folds of the tree', () => {
  // 10, open, depends on 11 and 12. 11, done, depends on 13 and 14, both done. 12, done, depends on 15, done, which
  // depends on 16, done, and 17, cancelled. 18, open, depends on 19, open, and 20, done. 21, cancelled, depends on 22,
  // open.
  const data: Items = {
    items: [
      item(10, 'open', [11, 12]),
      item(11, 'done', [13, 14]),
      item(12, 'done', [15]),
      item(13, 'done'),
      item(14, 'done'),
      item(15, 'done', [16, 17]),
      item(16, 'done'),
      item(17, 'cancelled'),
      item(18, 'open', [19, 20]),
      item(19, 'open'),
      item(20, 'done'),
      item(21, 'cancelled', [22]),
      item(22, 'open'),
    ],
  };

  it('fold an item where neither it nor anything under it is open, and leave the others unfolded, each counting what stands under it by how it stands', () => {
    expect(drawnLines(markedTree(data, ALL))).toEqual([
      '10',
      '  11 folded done 2',
      '  12 folded done 2 cancelled 1',
      '18',
      '  19',
      '  20',
      '21',
      '  22',
    ]);
    // A folded item still holds what stands under it; an item with nothing under it has no fold.
    const [ten] = markedTree(data, ALL);
    expect(ten.fold).toEqual({ folded: false, under: { open: 0, done: 6, cancelled: 1, elsewhere: 0 } });
    expect(ten.children[0].children.map((c) => c.id)).toEqual([13, 14]);
    expect(ten.children[0].children[0].fold).toBeNull();
  });

  it('fold or unfold an item as the owner last chose, over their own rule', () => {
    const chosen = new Map([
      [12, false],
      [21, true],
    ]);
    expect(drawnLines(markedTree(data, ALL, chosen))).toEqual([
      '10',
      '  11 folded done 2',
      '  12',
      '    15 folded done 1 cancelled 1',
      '18',
      '  19',
      '  20',
      '21 folded open 1',
    ]);
  });

  it('fold the shadows under an item as well, an item with shadows alone under it too, counting them apart', () => {
    // 1, open, depends on 2 and 3, both open, which stand under it; 4, done, depends on 2, and 5, open, on 3: a shadow
    // of each stands under them, alone. 6, done, depends on 7, done, and on 2, its shadow beside 7.
    const shadowed: Items = {
      items: [
        item(1, 'open', [2, 3]),
        item(2, 'open'),
        item(3, 'open'),
        item(4, 'done', [2]),
        item(5, 'open', [3]),
        item(6, 'done', [7, 2]),
        item(7, 'done'),
      ],
    };
    expect(drawnLines(markedTree(shadowed, ALL))).toEqual([
      '1',
      '  2',
      '  3',
      '4 folded elsewhere 1',
      '5',
      '  3 shadow',
      '6 folded done 1 elsewhere 1',
    ]);
    const five = markedTree(shadowed, ALL).find((s) => s.id === 5);
    expect(five?.fold).toEqual({ folded: false, under: { open: 0, done: 0, cancelled: 0, elsewhere: 1 } });
  });

  it('count and fold only what the boxes ticked show, and hide what is under an item whatever the boxes show', () => {
    expect(drawnLines(markedTree(data))).toEqual(['10', '18', '  19', '21', '  22']);
    expect(drawnLines(markedTree(data, new Set(['done'])))).toEqual([
      '10',
      '  11 folded done 2',
      '  12 folded done 2',
      '18',
      '  20',
    ]);
    expect(drawnLines(markedTree(data, new Set(['open']), new Map([[18, true]])))).toEqual([
      '10',
      '18 folded open 1',
      '21',
      '  22',
    ]);
  });
});

describe('the folds of the keys o and O', () => {
  const round: Now = { kind: 'round', cell: 'plan', run: 1, round: 1, since: 0 };
  /// Item `n`, open, its work under way: a round of it runs.
  const going = (n: number, dependsOn: number[] = []): Item => ({ ...item(n, 'open', dependsOn), work: work(n, round) });
  // 1, open, depends on 2 and 5. 2, open, depends on 3, whose work is under way and which depends on 4, done. 5, open,
  // depends on 6, done, over 8, which merged after it had begun, and on 7, whose round runs but which is paused. 9,
  // done, depends on 10, under way. 11, under way, depends on 12, done. 13, open, depends on 14, open and not begun, and
  // on 3, whose shadow stands under it.
  const data: Items = {
    items: [
      item(1, 'open', [2, 5]),
      item(2, 'open', [3]),
      going(3, [4]),
      item(4, 'done'),
      item(5, 'open', [6, 7]),
      item(6, 'done', [8]),
      { ...going(7), work: { ...work(7, round), paused: 'owner' } },
      { ...item(8, 'done'), work: { ...work(8, NOW.done), from: 1 } },
      item(9, 'done', [10]),
      going(10),
      going(11, [12]),
      item(12, 'done'),
      item(13, 'open', [14, 3]),
      item(14, 'open'),
    ],
  };
  const sorted = (ids: number[]) => [...ids].sort((a, b) => a - b);

  it('fold, at every level, each item under which no work is under way: begun, not ended and not paused', () => {
    // Not 1 and 2, over 3; nor 9, over 10. A paused work (7), one that ended (8) and one not begun (14) are not under
    // way; the item's own work (11) and a shadow's (3 under 13) do not count.
    expect(sorted(quietFolds(markedTree(data, ALL)))).toEqual([3, 5, 6, 11, 13]);
  });

  it('leave folded, once an item it folded is unfolded, the next level under it', () => {
    const chosen = new Map(quietFolds(markedTree(data, ALL)).map((id): [number, boolean] => [id, true]));
    chosen.set(5, false);
    expect(drawnLines(markedTree(data, ALL, chosen))).toEqual([
      '1',
      '  2',
      '    3 folded done 1',
      '  5',
      '    6 folded done 1',
      '    7',
      '9',
      '  10',
      '11 folded done 1',
      '13 folded open 1 elsewhere 1',
    ]);
  });

  it('fold only what the tree shows, by the boxes ticked', () => {
    // With only open items shown, 6 and 12, done, are not in the tree: 5 is over 7 alone, and 11 has nothing under it.
    expect(sorted(quietFolds(markedTree(data)))).toEqual([5, 13]);
  });

  it('leave unfolded each item with an item the owner follows under it, at any depth, whether or not its work moves', () => {
    /// The item, which the owner follows.
    const followed = (i: Item): Item => ({ ...i, work: { ...i.work, followed: true } });
    // 1, open, depends on 2, open, which depends on 3, open and followed: nothing moves under 1 or 2. 4, open, depends
    // on 5, open, nothing followed. 6, followed, depends on 7: its own follow does not keep it unfolded.
    const quiet: Items = {
      items: [
        item(1, 'open', [2]),
        item(2, 'open', [3]),
        followed(item(3, 'open')),
        item(4, 'open', [5]),
        item(5, 'open'),
        followed(item(6, 'open', [7])),
        item(7, 'open'),
      ],
    };
    expect(sorted(quietFolds(markedTree(quiet)))).toEqual([4, 6]);
  });

  it('unfold at O every item with a fold, and no other', () => {
    expect(sorted(foldable(markedTree(data, ALL)))).toEqual([1, 2, 3, 5, 6, 9, 11, 13]);
  });
});

describe('what the owner follows, in the tree', () => {
  /// The item, which the owner follows, with these sections of its card new in it and these messages of it not read.
  const followed = (i: Item, news: Region[] = [], unreadMessages: Region[] = []): Item => ({
    ...i,
    work: { ...i.work, followed: true, news, unreadMessages },
  });
  // 1, open, depends on 2, done, and 3, cancelled, both followed. 4, done, depends on 5, done and followed. 6, done,
  // depends on 7, done, neither followed.
  const data: Items = {
    items: [
      item(1, 'open', [2, 3]),
      followed(item(2, 'done')),
      followed(item(3, 'cancelled')),
      item(4, 'done', [5]),
      followed(item(5, 'done')),
      item(6, 'done', [7]),
      item(7, 'done'),
    ],
  };

  it('says how long the rounds of the work were under way, counting on from when one began, and nothing of an item with no round of its own', () => {
    const took = (n: number, now: Now, over: Partial<Summary> = {}): Summary => {
      const w = work(n, now);
      return { ...w, from: 1, spent: { ...w.spent, workingMs: n * 1000 }, ...over };
    };
    const asked: Now = { kind: 'waits', at: 'plan', on: [] };
    const round: Now = { kind: 'round', cell: 'plan', run: 2, round: 1, since: 9000 };
    const tree: Items = {
      items: [
        item(1, 'open', [2, 3, 4, 5, 6, 7, 8]),
        { ...item(2, 'done'), work: took(2, { kind: 'merged', time: 7000 }) },
        { ...item(3, 'cancelled'), work: took(3, { kind: 'cancelled', time: 9000 }) },
        { ...item(4, 'open'), work: took(4, asked) },
        { ...item(5, 'open'), work: took(5, round) },
        { ...item(6, 'cancelled'), work: took(6, { kind: 'cancelled', time: 9000 }, { from: null }) },
        { ...item(7, 'done'), work: took(7, { kind: 'merged', time: 9000 }, { unreadable: true }) },
        { ...item(8, 'done'), work: took(8, { kind: 'merged', time: 9000 }, { delivers: true }) },
      ],
    };
    const [one] = markedTree(tree, ALL);
    expect(one.children.map((s) => [s.id, s.went])).toEqual([
      [2, { ms: 2000, since: null }],
      [3, { ms: 3000, since: null }],
      [4, { ms: 4000, since: null }],
      [5, { ms: 5000, since: 9000 }],
      [6, null],
      [7, null],
      [8, null],
    ]);
  });

  it('marks each item the owner follows, as the engine says, and no shadow', () => {
    const marks = (roots: Shown[]): [number, boolean][] =>
      roots.flatMap((r): [number, boolean][] => [[r.id, r.followed], ...marks(r.children)]);
    expect(marks(markedTree(data, ALL))).toEqual([
      [1, false],
      [2, true],
      [3, true],
      [4, false],
      [5, true],
      [6, false],
      [7, false],
    ]);
    const shadowed: Items = { items: [item(8, 'open', [9]), followed(item(9, 'open')), item(10, 'open', [9])] };
    expect(markedTree(shadowed).map((r) => [r.id, r.children.map((c) => [c.id, c.shadow, c.followed])])).toEqual([
      [8, [[9, false, true]]],
      [10, [[9, true, false]]],
    ]);
  });

  it('shows an item the owner follows, done or cancelled, whatever the boxes tick, with what stands over it', () => {
    expect(drawnLines(markedTree(data))).toEqual(['1', '  2', '  3', '4', '  5']);
    expect(drawnLines(markedTree(data, new Set()))).toEqual(['1', '  2', '  3', '4', '  5']);
    // Let go, it is hidden with its box.
    expect(drawnLines(markedTree(withFollows(data, new Map([[2, false]]))))).toEqual(['1', '  3', '4', '  5']);
  });

  it('keeps unfolded, by the tree\'s own rule, an item with an item the owner follows under it, and folds the others that rule folds', () => {
    expect(drawnLines(markedTree(data, ALL))).toEqual(['1', '  2', '  3', '4', '  5', '6 folded done 1']);
    // The owner's own choice still wins.
    expect(drawnLines(markedTree(data, ALL, new Map([[4, true]])))).toEqual([
      '1',
      '  2',
      '  3',
      '4 folded done 1',
      '6 folded done 1',
    ]);
  });

  it('draws at once what the owner asked of following an item, nothing new or unread in one let go, and leaves alone what the engine already says', () => {
    const news: Region[] = [{ kind: 'section', block: 'plan', read: null }];
    const unread: Region[] = [{ kind: 'talk', n: 1 }];
    const read: Items = { items: [followed(item(1, 'open'), news, unread), item(2, 'open')] };
    const asked = withFollows(
      read,
      new Map([
        [1, false],
        [2, true],
      ]),
    );
    expect(asked.items.map((i) => [i.number, i.work.followed, i.work.news ?? [], i.work.unreadMessages ?? []])).toEqual([
      [1, false, [], []],
      [2, true, [], []],
    ]);
    expect(withFollows(read, new Map([[1, true]])).items[0]).toBe(read.items[0]);
    expect(withFollows(read, new Map())).toBe(read);
  });

  it('draws at once the unread messages the owner turned, while the engine still says what it said when they were turned, and leaves alone what it says otherwise', () => {
    const one: Region = { kind: 'reply', block: 'words', at: 7, version: 1 };
    const two: Region = { kind: 'talk', n: 3 };
    const read: Items = { items: [followed(item(1, 'open'), [], [one, two]), followed(item(2, 'open'), [], [one])] };
    // Item 1's owner read the reply; item 2's was turned from an earlier read, which the engine has moved past.
    const turned = withUnread(
      read,
      new Map([
        [1, { base: [two, one], now: [two] }],
        [2, { base: [], now: [] }],
      ]),
    );
    expect(turned.items.map((i) => [i.number, i.work.unreadMessages])).toEqual([
      [1, [two]],
      [2, [one]],
    ]);
    expect(turned.items[1]).toBe(read.items[1]);
    expect(withUnread(read, new Map())).toBe(read);
  });

  it('says two lists of messages are the same whatever their order, and that an absent list is an empty one', () => {
    const one: Region = { kind: 'reply', block: 'words', at: 7, version: 1 };
    const two: Region = { kind: 'talk', n: 3 };
    expect(sameUnread([one, two], [two, one])).toBe(true);
    expect(sameUnread([one], [two])).toBe(false);
    expect(sameUnread([one], [one, two])).toBe(false);
    expect(sameUnread(undefined, [])).toBe(true);
    expect(sameUnread(undefined, [two])).toBe(false);
  });
});

describe('the search of the items', () => {
  // 1 depends on 2 and 3, and 2 on 4; 5, cancelled, and 65 stand alone.
  const named = (i: Item, title: string): Item => ({ ...i, title });
  const data: Items = {
    items: [
      named(item(1, 'open', [2, 3]), 'Find an item'),
      named(item(2, 'done', [4]), 'Show the legend'),
      named(item(3, 'open'), '搜索条目'),
      named(item(4, 'done'), 'Draw the marks'),
      named(item(5, 'cancelled'), 'Find nothing'),
      named(item(65, 'open'), 'Read the record'),
    ],
  };
  const found = (query: string) => findItems(data, query).map((i) => i.number);

  it('finds an item by its number, with or without #, and as the number is typed, the items whose number begins so', () => {
    expect(found('65')).toEqual([65]);
    expect(found('#65')).toEqual([65]);
    expect(found(' 3 ')).toEqual([3]);
    expect(found('6')).toEqual([65]);
    // The very number first, then the others it begins.
    expect(found('1')).toEqual([1]);
    const typed: Items = { items: [item(26, 'open'), item(2, 'done'), item(27, 'open'), item(260, 'cancelled')] };
    expect(findItems(typed, '2').map((i) => i.number)).toEqual([2, 26, 27, 260]);
    expect(findItems(typed, '26').map((i) => i.number)).toEqual([26, 260]);
  });

  it('takes numbers joined by `-` for no path: it finds only what a title holds of them', () => {
    expect(found('1-2')).toEqual([]);
    expect(found('1-')).toEqual([]);
  });

  it('finds the items whose title holds what is typed, in any case and as Chinese is typed, open, done or cancelled', () => {
    expect(found('find')).toEqual([1, 5]);
    expect(found('LEGEND')).toEqual([2]);
    expect(found('搜索')).toEqual([3]);
    expect(found('nowhere')).toEqual([]);
  });

  it('finds nothing for nothing typed, and at most eight', () => {
    expect(found('  ')).toEqual([]);
    const many: Items = { items: Array.from({ length: 12 }, (_, k) => named(item(k + 1, 'open'), `Fix ${k + 1}`)) };
    expect(findItems(many, 'fix')).toHaveLength(8);
  });
});

describe('what a card shows of an item', () => {
  const waits: Now = {
    kind: 'waits',
    at: 'implement',
    on: [
      { kind: 'halt', halt: 1, who: 'owner', what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } } },
      { kind: 'halt', halt: 3, who: null, what: { kind: 'tool', name: 'ci', input: '' } },
      { kind: 'precondition', test: 'confirmed', words: 'The owner confirmed it', by: [{ kind: 'owner' }] },
      {
        kind: 'precondition',
        test: 'may_start',
        words: 'The items it depends on are merged',
        by: [{ kind: 'outside', source: 'dependencies' }],
      },
      { kind: 'precondition', test: 'checked', words: 'The check before the merge passed', by: [{ kind: 'cell', cell: 'M1' }] },
      { kind: 'limit', runs: 3, by: 'review' },
    ],
  };

  it('counts the things a work waits on the owner for as the engine\'s list says, and nothing of what it waits for that the list leaves out', () => {
    const listed = [
      { key: 'limit', why: "The cell's run had 2 returns sent back, which is its limit.", ends: { kind: 'goOn' as const, halt: 1 } },
      { key: 'write-confirmed', why: 'implement requires test = confirmed, which confirmed keeps from holding.', ends: { kind: 'write' as const, block: 'confirmed', value: 'yes' } },
      { key: 'answer-which', why: 'Which?', ends: { kind: 'answer' as const, question: 'which', version: 1 } },
    ];
    expect(asksOf({ waits: listed })).toBe(3);
    expect(asksOf({ waits: [] })).toBe(0);
    // A card's mark is the same count.
    const shown = markedTree({ items: [{ ...item(1, 'open'), work: { ...work(1, waits, ['done', 'resting', 'notYet']), waits: listed } }] });
    expect(shown[0].asks).toBe(3);
  });

  it('stands every item an item depends on under it, open, done or cancelled', () => {
    const items = [item(1, 'open', [2, 3, 4]), item(2, 'open'), item(3, 'done'), item(4, 'cancelled')];
    const shown = markedTree({ items }, ALL);
    expect(shown[0].children.map((s) => [s.id, s.standing])).toEqual([
      [2, 'open'],
      [3, 'done'],
      [4, 'cancelled'],
    ]);
  });

  it('shows the work of an item once it has begun, and while it goes on', () => {
    const notBegun = item(1, 'open', [2, 3]);
    const listed: Wait[] = ['limit', 'write-confirmed', 'answer-which'].map((key) => ({ key, why: `${key}.`, ends: { kind: 'resume' } }));
    const begun: Item = { ...item(2, 'open'), work: { ...work(2, waits, ['done', 'resting', 'notYet']), waits: listed } };
    const shown = markedTree({ items: [notBegun, begun, item(3, 'done')] });
    expect(shown[0].work).toBeNull();
    const w = shown[0].children[0];
    expect(w.asks).toBe(3);
    expect(w.work).toMatchObject({ number: 20, usdMicros: 1_500_000, lately: null });
    expect(w.work?.cells.map((c) => c.state)).toEqual(['done', 'resting', 'notYet']);
  });

  it("carries what a work whose flow never ends spent over the last 24 hours, as the engine gives it of it alone", () => {
    const lately = { usdMicros: 2_500_000, unpriced: false, line: null, past: false, days: 3, least: 19 };
    const endless: Item = { ...item(1, 'open'), work: { ...work(1, NOW.open, ['done', 'resting', 'notYet']), lately } };
    const [shown] = markedTree({ items: [endless] });
    expect(shown.work?.lately).toEqual(lately);
    expect(shown.went).toBeNull();
  });

  it("draws an item whose work's flow delivers, as the engine says, as a deliverable with no row of its work", () => {
    const delivering: Item = { ...item(1, 'open', [2]), work: { ...work(1, NOW.open), delivers: true } };
    const shown = markedTree({ items: [delivering, item(2, 'open')] });
    expect(shown[0].deliver).toBe(true);
    expect(shown[0].work).toBeNull();
    // A work whose flow does not deliver is no deliverable, whatever its flow is called.
    const making: Item = { ...item(1, 'open', [2]), work: { ...work(1, NOW.open), flow: 'deliver', delivers: false } };
    const made = markedTree({ items: [making, item(2, 'open')] });
    expect(made[0].deliver).toBe(false);
  });

  it('gives a work that has not run a round no second row, its colours only where it is stuck or waits for the owner', () => {
    const paused: Item = {
      ...item(1, 'open', [4]),
      work: work(1, { kind: 'paused', ran: false, at: 'plan', by: 'owner', why: null }),
    };
    const fault: Item = { ...item(2, 'open'), work: work(2, { kind: 'fault', words: 'No session' }) };
    const owner: Now = {
      kind: 'waits',
      at: 'plan',
      on: [{ kind: 'precondition', test: 'read', words: 'The owner read it', by: [{ kind: 'owner' }] }],
    };
    const ruling: Wait = { key: 'write-read', why: 'plan requires test = read, which read keeps from holding.', ends: { kind: 'write', block: 'read', value: 'yes' } };
    const waiting: Item = { ...item(3, 'open'), work: keyed({ ...work(3, owner), waits: [ruling] }) };
    // Brought over from elsewhere: its first cell stands done, and no round of it ever ran.
    const held: Now = { kind: 'paused', ran: false, at: 'implement', by: 'owner', why: null };
    const brought: Item = { ...item(5, 'open'), work: { ...work(5, held, ['done', 'notYet', 'notYet']), from: null } };
    const shown = markedTree({ items: [paused, fault, waiting, item(4, 'open'), brought] });
    // Paused before its first round, as the one brought over is, it is drawn as an open item with no work; stuck, or
    // waiting for the owner, the card takes the work's state, with no time of a first round and so no second row.
    expect(shown.map((s) => [s.id, s.work?.now.kind ?? null, s.work?.from ?? null])).toEqual([
      [1, null, null],
      [2, 'fault', null],
      [3, 'waits', null],
      [5, null, null],
    ]);
    // Not begun, it still says what it waits on the owner for.
    expect(shown[2].asks).toBe(1);
    // Once its first round has begun, the same work paused is drawn, with the time of that round.
    const after: Now = { kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null };
    const ran = markedTree({ items: [{ ...paused, work: { ...work(1, after), from: 1 } }, item(4, 'open')] });
    expect([ran[0].work?.now.kind, ran[0].work?.from]).toEqual(['paused', 1]);
  });
});

describe('what the owner has not read in an item', () => {
  /// An open item the owner follows, with this many messages of its conversation not read, and the sections of its card
  /// that are new, which no count of the card reads.
  const unread = (number: number, messages: number, sections = 0): Item => ({
    ...item(number, 'open'),
    work: {
      ...work(number, NOW.open),
      followed: true,
      news: Array.from({ length: sections }, (_, at): Region => ({ kind: 'section', block: `section_${at}`, read: null })),
      unreadMessages: Array.from({ length: messages }, (_, n): Region => ({ kind: 'talk', n })),
    },
  });
  const items = [unread(1, 0), unread(2, 1), unread(3, 2, 1), unread(4, 3), unread(5, 0, 2), item(6, 'open')];

  it("is the engine's word, as the card shows it: how many messages are not read, none where it says nothing, and the new sections of the card counted by nothing", () => {
    const shown = markedTree({ items });
    expect(shown.map((s) => [s.id, s.unread])).toEqual([
      [1, 0],
      [2, 1],
      [3, 2],
      [4, 3],
      [5, 0],
      [6, 0],
    ]);
  });

  it('has something unread where a message is not read, and not where only a section of the card is new', () => {
    expect(markedTree({ items }).map((s) => [s.id, hasUnread(s)])).toEqual([
      [1, false],
      [2, true],
      [3, true],
      [4, true],
      [5, false],
      [6, false],
    ]);
  });

  it('walks the items by how many messages each has not read, in the order of the tree, as it walks the stops', () => {
    const tree = markedTree({ items });
    expect(walkOrder(tree).map((o) => [o.id, o.stops])).toEqual([[1, 0], [2, 0], [3, 0], [4, 0], [5, 0], [6, 0]]);
    expect(walkOrder(tree, (s) => s.unread).map((o) => [o.id, o.stops])).toEqual([
      [1, 0],
      [2, 1],
      [3, 2],
      [4, 3],
      [5, 0],
      [6, 0],
    ]);
  });
});

describe('why the tree of a project shows no item', () => {
  const only = (standing: 'open' | 'done' | 'cancelled') => new Set<'open' | 'done' | 'cancelled'>([standing]);
  const elsewhere = (n: number, standing: 'open' | 'done' | 'cancelled', project: string): Item => ({
    ...item(n, standing),
    project,
  });

  it('says there is no item where the project has none, whatever the boxes tick', () => {
    const data: Items = { items: [item(1, 'open')] };
    expect(emptyOf(data, only('open'), 'Birch')).toEqual({ kind: 'none' });
    expect(emptyOf(data, new Set(STANDINGS), 'Birch')).toEqual({ kind: 'none' });
  });

  it('says that the boxes hide every item, how many, and which boxes to tick, those that hide one', () => {
    const data: Items = { items: [item(1, 'open'), item(2, 'open'), item(3, 'done')] };
    // Only Open is unticked of what hides an open item: the done one is hidden too, its box unticked.
    expect(emptyOf(data, new Set(), 'wf-agents')).toEqual({ kind: 'hidden', count: 3, unticked: ['open', 'done'] });
    // Only open items, Open unticked: Done and Cancelled would show nothing, and are not named.
    const open: Items = { items: [item(1, 'open')] };
    expect(emptyOf(open, only('done'), 'wf-agents')).toEqual({ kind: 'hidden', count: 1, unticked: ['open'] });
    // Only done and cancelled items, as the first load shows them: the boxes to tick are those two.
    const ended: Items = { items: [item(1, 'done'), item(2, 'cancelled'), item(3, 'done')] };
    expect(emptyOf(ended, only('open'), 'wf-agents')).toEqual({ kind: 'hidden', count: 3, unticked: ['done', 'cancelled'] });
  });

  it('says nothing where an item of the project is shown, or only the project asked for is looked at', () => {
    const data: Items = { items: [item(1, 'open'), item(2, 'done'), elsewhere(3, 'open', 'Birch')] };
    expect(emptyOf(data, only('open'), 'wf-agents')).toBeNull();
    // The items of another project do not count for this one: its own are hidden.
    expect(emptyOf(data, only('cancelled'), 'wf-agents')).toEqual({ kind: 'hidden', count: 2, unticked: ['open', 'done'] });
  });
});

