// @vitest-environment happy-dom
import '../dom-setup';

import { act, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { useBarItems } from '../Engine';
import { CHOICE_KEYS } from '../kept';
import { stateKeyOf } from '../testing';
import type { Changed, Items } from '../works-api';
import { fixtureCopies, fixtureItems } from './fixtures';
import { dollars, UNREADABLE_FIGURE } from './words';
import { keptSame, type Source, SourceContext } from './source';
import { WorksList } from './WorksList';

/// How many rows of works were drawn: each row's drawing names its item once, and nothing else of the list does (the
/// head of a project's group says what its works cost, as each row does, so what a work cost counts no rows), so the
/// names of items count the rows drawn.
const drawn = vi.hoisted(() => ({ rows: 0 }));
vi.mock('./words', async (original) => {
  const words = await original<typeof import('./words')>();
  return {
    ...words,
    itemName: (...args: Parameters<typeof words.itemName>) => {
      drawn.rows += 1;
      return words.itemName(...args);
    },
  };
});

let unmounts: (() => void)[] = [];
// Every state shown, so that each work drawn is listed.
beforeEach(() => localStorage.setItem(CHOICE_KEYS.worksHidden, ''));
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
  localStorage.clear();
});

/// How many works the list is measured with: several hundred, as the owner's engine comes to hold.
const MANY = 500;

/// The fixtures' items, again and again under new numbers, until there are `n`: each read gives new objects, as a read
/// of the interface does.
function manyItems(n: number, changedWork: number | null = null): Items {
  const base = fixtureItems().items;
  const items = Array.from({ length: n }, (_, i) => {
    const item = structuredClone(base[i % base.length]);
    item.number = 1000 + i;
    item.title = `${item.title} ${i}`;
    item.work.number = 2000 + i;
    item.work.item = item.number;
    if (item.work.number === changedWork) {
      item.work.last = (item.work.last ?? 0) + 60_000;
      item.work.now = { kind: 'round', cell: 'review', run: 9, round: 1, since: item.work.last };
      item.work.state = stateKeyOf(item.work);
    }
    return item;
  });
  return { items, outage: null };
}

/// A source whose items are `n` works, one of them changed once `changed` is set; it counts its reads of the items, and
/// tells the parts that listen of a change when the test says.
interface ManySource {
  reads: number;
  changedWork: number | null;
  changed: (c: Changed) => void;
  source: Source;
}

function manySource(n: number): ManySource {
  const listening = new Set<{ onChanged: (c: Changed) => void; onOpened: () => void }>();
  const s: ManySource = {
    reads: 0,
    changedWork: null,
    changed: (c: Changed) => listening.forEach((l) => l.onChanged(c)),
    source: {
      loadCopies: async () => fixtureCopies(),
      loadProjects: async () => ({ names: [] }),
      loadItems: async (): Promise<Items> => {
        s.reads += 1;
        return manyItems(n, s.changedWork);
      },
      loadWork: async () => {
        throw new Error('not read here');
      },
      loadVersion: async () => {
        throw new Error('not read here');
      },
      loadDoing: async () => {
        throw new Error('not read here');
      },
      followDoing: () => () => undefined,
      loadChanges: async () => {
        throw new Error('not read here');
      },
      loadDiff: async () => {
        throw new Error('not read here');
      },
      loadSystem: async () => {
        throw new Error('not read here');
      },
      loadRound: async () => {
        throw new Error('not read here');
      },
      loadTold: async () => {
        throw new Error('not read here');
      },
      loadHalt: async () => {
        throw new Error('not read here');
      },
      loadTalk: async () => {
        throw new Error('not read here');
      },
      sayInTalk: async () => {
        throw new Error('not said here');
      },
      act: async () => null,
      changes: (onChanged, onOpened) => {
        const l = { onChanged, onOpened };
        listening.add(l);
        return () => listening.delete(l);
      },
    },
  };
  return s;
}

async function settle() {
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
}

function draw(element: ReactNode, source: Source): HTMLElement {
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  act(() => root.render(<SourceContext.Provider value={source}>{element}</SourceContext.Provider>));
  unmounts.push(() => act(() => root.unmount()));
  return container;
}

/// The bar's reading of the items, which the test draws beside the list.
function BarProbe() {
  const { items } = useBarItems();
  return <span className="bar-probe">{items?.items.length ?? 0}</span>;
}

describe('the list of works with several hundred works', () => {
  it('draws every row once, and on a change of one work draws its row again and no other', async () => {
    const s = manySource(MANY);
    drawn.rows = 0;
    const page = draw(<WorksList />, s.source);
    await settle();
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(MANY);
    expect(drawn.rows).toBe(MANY);
    drawn.rows = 0;
    const changed = 2000 + 7;
    s.changedWork = changed;
    act(() => s.changed({ works: [changed], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(page.querySelector(`tr[data-work="${changed}"] .now-words`)?.textContent).toBe('Running · review');
    expect(drawn.rows).toBe(1);
    // Read again with nothing changed, no row is drawn again.
    drawn.rows = 0;
    act(() => s.changed({ works: [2000], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(drawn.rows).toBe(0);
  }, 60_000);

  it('reads the items once for the bar and the list, once for a burst of changes, and not for the copies', async () => {
    const s = manySource(20);
    draw(
      <>
        <BarProbe />
        <WorksList />
      </>,
      s.source,
    );
    await settle();
    expect(s.reads).toBe(1);
    act(() => {
      for (let i = 0; i < 10; i += 1) s.changed({ works: [2000 + i], items: false, copies: false, accounts: false, observations: false });
    });
    await settle();
    // The first change reads at once; the nine that came while it was under way, once after it.
    expect(s.reads).toBe(3);
    act(() => s.changed({ works: [], items: false, copies: true, accounts: false, observations: false }));
    await settle();
    expect(s.reads).toBe(3);
  });

  it('keeps each item that did not change as the object it was, and the whole list where none did', () => {
    const before = manyItems(30);
    expect(keptSame(before, manyItems(30))).toBe(before);
    const after = keptSame(before, manyItems(30, 2003));
    expect(after).not.toBe(before);
    expect(after.items.filter((item, i) => item !== before.items[i]).map((item) => item.work.number)).toEqual([2003]);
  });
});

describe('the list of works where the installation\'s projects cannot be read', () => {
  // Fails where a failed read of the projects is taken as no projects with no word of it, or where the message stands
  // although they were read.
  it('says why, and that the list holds only the projects of the works, draws the list as it is, and says nothing where they were read', async () => {
    const s = manySource(3);
    const failing: Source = { ...s.source, loadProjects: () => Promise.reject(new Error('/api/v1/projects answered 500')) };
    const page = draw(<WorksList />, failing);
    await settle();
    expect(page.querySelector('.read-failed')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      "The page could not read the installation's projects: /api/v1/projects answered 500. A project with no item yet is not listed.",
    );
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(3);
    const read = draw(<WorksList />, s.source);
    await settle();
    expect(read.querySelector('.read-failed')).toBeNull();
  });
});

describe('the list of works read again', () => {
  // Fails where a re-read that fails is taken as no change of the list, or where the line is said without what is shown
  // from before.
  it('says that the list could not be read again, with why, and that what is shown is from before', async () => {
    const s = manySource(3);
    let reads = 0;
    const failing: Source = {
      ...s.source,
      loadItems: async (): Promise<Items> => {
        reads += 1;
        if (reads > 1) throw new Error('/api/v1/items answered 502');
        return manyItems(3, null);
      },
    };
    const page = draw(<WorksList />, failing);
    await settle();
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(3);
    act(() => s.changed({ works: [2000], items: false, copies: false, accounts: false, observations: false }));
    await settle();
    expect(page.querySelector('.read-failed')?.textContent?.replace(/\s+/g, ' ').trim()).toBe(
      'The works could not be read again: /api/v1/items answered 502. What is shown is from before.',
    );
    expect(page.querySelectorAll('tbody tr.work-row')).toHaveLength(3);
  });
});

describe('the list of works where the engine could not work out a state', () => {
  it('says a broken state in its row and keeps the figures worked out, and draws a dash for what it could not read', async () => {
    const [a, b, c] = structuredClone(fixtureItems().items);
    for (const [i, item] of [a, b, c].entries()) {
      item.number = 7000 + i;
      item.project = 'wf-agents';
      item.work.number = 7500 + i;
      item.work.item = item.number;
      item.work.waits = [];
      item.work.spent = { ...item.work.spent, usdMicros: 2_000_000, workingMs: 61_000 };
    }
    // Its state could not be worked out and the rest of it was.
    b.work.now = { kind: 'broken', words: 'the driver names no turn' };
    b.work.state = 'broken';
    // Nothing of it could be read, and what it holds there is not a cost.
    c.work.now = { kind: 'broken', words: 'round 1 of run 1 was given nothing' };
    c.work.state = 'broken';
    c.work.unreadable = true;
    c.work.cells = [];
    c.work.spent = { ...c.work.spent, usdMicros: 9_000_000, workingMs: 9_000_000 };
    const s = manySource(0);
    const source: Source = { ...s.source, loadItems: async () => ({ items: [a, b, c], outage: null }) };
    const page = draw(<WorksList />, source);
    await settle();
    const row = (work: number) => page.querySelector(`tr[data-work="${work}"]`) as HTMLElement;
    expect(row(7501).querySelector('.now-words')?.textContent).toMatch(/^Broken/);
    expect(row(7502).querySelector('.now-words')?.textContent).toMatch(/^Broken/);
    // Read, it shows its cost and time as every work does.
    expect(row(7501).querySelector('.col-cost')?.textContent).toBe(dollars(2_000_000));
    expect(row(7501).querySelector('.col-time')?.textContent).not.toBe(UNREADABLE_FIGURE.shown);
    // Not read, it shows a dash in the three columns that hold what was not read, and no strip.
    for (const column of ['.col-cost', '.col-time', '.col-cells']) {
      expect(row(7502).querySelector(column)?.textContent).toBe(UNREADABLE_FIGURE.shown);
    }
    expect(row(7502).querySelector('.col-cells svg, .col-cells .strip')).toBeNull();
    // What the project's works cost leaves it out.
    expect(page.querySelector('[title="What its works cost"]')?.textContent).toBe(dollars(4_000_000));
  });
});
