// The window of a project's root, its architect's item, in a real browser (Chromium), where the page's styles lay it
// out: what the architect does now is one line, with how many things wait on the owner at its right end; each act of a
// batch it asked for stands on a line of its own; and each change of an item's record says who made it and when on
// one line, what it did under it.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { flushSync } from 'react-dom';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { HaltPage, Item, TalkPage, VersionPage, WorkPage } from '../works-api';
import { INTERFACE, type Source, SourceContext } from '../works/source';
import { WINDOW_SECTIONS } from '../works/words';
import { BATCH_ANSWER, CONTENTS, architectPage, letOnItem } from './architect.fixtures';
import { ItemPanel } from './ItemWindow';
import { talkOf } from './talk';
import type { Step } from '../works-api';
import { recordPartOf } from '../works/record';

let root: Root | undefined;
let host: HTMLElement | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = undefined;
  host = undefined;
  localStorage.clear();
});

/// A read that never ends: what the Step tab reads of a round is not looked at here.
const never = <T,>(): Promise<T> => new Promise<T>(() => undefined);

const SOURCE: Source = {
  ...INTERFACE,
  loadVersion: (_work, block, number): Promise<VersionPage> =>
    // default: a version the fixtures keep no content of holds nothing.
    Promise.resolve({ block, number, content: CONTENTS[`${block}/${number}`] ?? '' }),
  loadHalt: (_work, halt): Promise<HaltPage> =>
    Promise.resolve({ halt, what: { kind: 'tool', name: 'act', input: '' }, result: BATCH_ANSWER }),
  loadRound: () => never(),
  loadTold: () => never(),
  loadDoing: () => never(),
  followDoing: () => () => undefined,
  loadSystem: () => never(),
  loadChanges: () => never(),
  loadDiff: () => never(),
  // The record of the item a test drew, read a page at a time as the engine gives it.
  loadRecord: (work, asked) => {
    const record = RECORDS.get(work);
    return record === undefined
      ? Promise.reject(new Error(`no record of ${work}`))
      : Promise.resolve(recordPartOf(record.item, record.steps, asked));
  },
};

/// The item each work's record is of and its work's steps, by the work's number, as a test sets them.
const RECORDS = new Map<number, { item: Item; steps: Step[] }>();

const TALK = (item: number): Promise<TalkPage> => Promise.resolve(talkOf(item, '', null, []));

/// Draws the window of this item, as wide as the console's window stands, in the look of the console.
function draw(item: Item, page: WorkPage): HTMLElement {
  host = document.createElement('div');
  host.className = 'console';
  host.style.width = '640px';
  document.body.append(host);
  const r = createRoot(host);
  root = r;
  flushSync(() =>
    r.render(
      <SourceContext.Provider value={SOURCE}>
        <ItemTitlesProvider items={null}>
          <ItemPanel
            item={item}
            page={{ page }}
            act={() => Promise.resolve(null)}
            loadVersion={SOURCE.loadVersion}
            loadTalk={TALK}
            sayInTalk={() => Promise.resolve({ n: 1 })}
            onTitle={() => undefined}
          />
        </ItemTitlesProvider>
      </SourceContext.Provider>,
    ),
  );
  return host;
}

const box = (el: Element) => el.getBoundingClientRect();

describe("the root's window, as the browser lays it out", () => {
  it('says what the architect does now on one line, with what waits on the owner at its right end', async () => {
    const { item, page } = architectPage(Date.now(), true);
    const el = draw(item, page);
    await expect.poll(() => el.querySelector('.cw-now-waits') !== null).toBe(true);
    const line = el.querySelector('.cw-now') as HTMLElement;
    const waits = el.querySelector('.cw-now-waits') as HTMLElement;
    const cell = line.querySelector('.cell-id') as HTMLElement;
    // One line: the cell and the count stand level, and the line is no taller than two of its words.
    expect(Math.abs(box(cell).top - box(waits).top)).toBeLessThan(box(cell).height);
    expect(box(line).height).toBeLessThan(2 * box(cell).height + 4);
    expect(box(line).right - box(waits).right).toBeLessThan(2);
  });

  it('stands each act of a batch on a line of its own, under the run that asked for it', async () => {
    const { item, page } = architectPage(Date.now());
    const el = draw(item, page);
    await expect.poll(() => el.querySelectorAll('[data-run="7"] .cw-did li').length).toBe(3);
    const acts = [...el.querySelectorAll('[data-run="7"] .cw-did li')].map(box);
    expect(acts[1].top).toBeGreaterThanOrEqual(acts[0].bottom - 1);
    expect(acts[2].top).toBeGreaterThanOrEqual(acts[1].bottom - 1);
    const head = el.querySelector('[data-run="7"] > .status-line') as HTMLElement;
    expect(acts[0].top).toBeGreaterThanOrEqual(box(head).bottom - 1);
  });

  it("says on one line who made each change of an item's record and when, and what it did under it", async () => {
    const { item: rootItem, page: rootPage } = architectPage(Date.now());
    const { item, steps } = letOnItem(rootItem, Date.now());
    const record = recordPartOf(item, steps).entries;
    const page = { ...rootPage, outline: { ...rootPage.outline, card: ['notes'] }, record, steps };
    RECORDS.set(item.work.number, { item, steps });
    const el = draw(item, page);
    const changesHead = () =>
      [...el.querySelectorAll<HTMLButtonElement>('.cw-fold-head')].find((h) =>
        h.textContent?.startsWith(WINDOW_SECTIONS.changes),
      );
    await expect.poll(() => changesHead() !== undefined).toBe(true);
    flushSync(() => changesHead()?.click());
    await expect.poll(() => el.querySelectorAll('.cw-change').length).toBe(4);
    const first = el.querySelector('.cw-change') as HTMLElement;
    const who = box(first.querySelector('.status-line > :first-child') as HTMLElement);
    const when = box(first.querySelector('.status-line > :last-child') as HTMLElement);
    const what = box(first.querySelector('p.cw-round-line') as HTMLElement);
    expect(Math.abs(who.top - when.top)).toBeLessThan(who.height);
    expect(what.top).toBeGreaterThanOrEqual(who.bottom - 1);
  });
});
