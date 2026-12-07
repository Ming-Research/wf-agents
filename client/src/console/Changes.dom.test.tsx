// @vitest-environment happy-dom
import '../dom-setup';

// The item's record of changes in its window (`Changes.tsx`), read a page at a time: folded, the section says how many
// entries the record holds and reads none; opened, it draws the latest ten, the ten before them at a press, and, as the
// record grows while it is open, the new entries above what it holds. Fails where the window reads the record while the
// section is folded, draws every entry at once, or loses what it held as the record grows.

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { Item, RecordAsked } from '../works-api';
import { recordPartOf } from '../works/record';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { PART_WORDS } from '../works/words';
import { ChangesPart } from './Changes';

let root: Root | undefined;
afterEach(() => {
  if (root !== undefined) act(() => root?.unmount());
  root = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

/// An item added at the time 0, an hour ago or so, with `count` changes, the n-th a second after the one before,
/// retitling it.
const changed = (count: number): Pick<Item, 'added' | 'history'> => ({
  added: Date.now() - 3_600_000,
  history: {
    first: { title: 'First', level: '2', dependsOn: [] },
    changes: Array.from({ length: count }, (_, i) => ({
      time: Date.now() - 3_600_000 + 1_000 * (i + 1),
      why: null,
      by: 'Owner' as const,
      what: { kind: 'title' as const, title: `First, ${i + 1}` },
    })),
  },
});

/// Draws the section of the record of an item with `count` changes, as the window gives it, and gives how to draw it
/// again once the record holds `more` changes; every read of the record it makes is kept.
function draw(count: number) {
  const asked: RecordAsked[] = [];
  let item = changed(count);
  const source: Source = {
    ...INTERFACE,
    loadRecord: (_work, wanted = {}) => {
      asked.push(wanted);
      return Promise.resolve(recordPartOf(item, [], wanted));
    },
  };
  const el = document.createElement('div');
  document.body.append(el);
  root = createRoot(el);
  const r = root;
  const render = (entries: number) =>
    act(() =>
      r.render(
        <SourceContext.Provider value={source}>
          <ItemTitlesProvider items={null}>
            <ChangesPart work={7} entries={entries} shut={true} onTurn={() => undefined} />
          </ItemTitlesProvider>
        </SourceContext.Provider>,
      ),
    );
  render(count + 1);
  const grow = (more: number) => {
    item = changed(more);
    render(more + 1);
  };
  return { el, asked, grow };
}

const settle = async () => {
  for (let i = 0; i < 3; i += 1) await act(async () => undefined);
};

/// What each entry drawn did, newest first.
const drawn = (el: HTMLElement) => [...el.querySelectorAll('.cw-change p.cw-round-line')].map((p) => p.textContent);

describe("the item's record of changes, read a page at a time", () => {
  it('says how many entries it holds while folded, draws ten as it opens, ten more at a press, and the new above as it grows', async () => {
    const { el, asked, grow } = draw(199);
    expect(el.querySelector('.cw-fold-count')?.textContent).toBe('200');
    await settle();
    expect(asked).toEqual([]);
    await act(async () => (el.querySelector('.cw-fold-head') as HTMLButtonElement).click());
    await settle();
    expect(drawn(el)).toHaveLength(10);
    expect(drawn(el)[0]).toBe('Titled it First, 199');
    const more = [...el.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(10));
    if (more === undefined) throw new Error('no button reads the page before');
    await act(async () => more.click());
    await settle();
    expect(drawn(el)).toHaveLength(20);
    expect(drawn(el).at(-1)).toBe('Titled it First, 180');
    // The record grows by one while the section is open: the latest twenty-one are read, the new one above.
    grow(200);
    await settle();
    expect(drawn(el)).toHaveLength(21);
    expect(drawn(el)[0]).toBe('Titled it First, 200');
    expect(el.querySelector('.cw-fold-count')?.textContent).toBe('201');
    expect(asked.map((a) => a.count)).toEqual([10, 10, 21]);
  });
});
