// @vitest-environment happy-dom
import '../dom-setup';

// A section's earlier versions, read from the engine a page at a time (`EarlierVersions`): the button counts every
// earlier version that holds something, the first press reads the first page and the one past it, so that the oldest
// drawn is lit against the version before it, and each press under them draws the next page. Fails where the versions
// are read one request each all at once, where a version that holds nothing is drawn or counted, or where the oldest
// version drawn is not lit against the one before it.

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { Version } from '../works-api';
import { versionsPartOf } from '../works/pages';
import type { Reader } from '../works/source';
import { PART_WORDS, VERSION_WORDS } from '../works/words';
import { EarlierVersions } from './CardParts';

let root: Root | undefined;
afterEach(() => {
  if (root !== undefined) act(() => root?.unmount());
  root = undefined;
  document.body.innerHTML = '';
});

/// A datum of 31 versions, the fifteenth of which holds nothing, each written by the owner a minute after the one before.
const VERSIONS: Version[] = Array.from({ length: 31 }, (_, i) => ({
  at: 10 + i,
  number: i + 1,
  time: Date.now() - (31 - i) * 60_000,
  by: { kind: 'owner' },
  meaning: i + 1,
  value: null,
  saidTo: null,
  chars: 20,
  empty: i === 14,
})) as Version[];

/// What a version holds: an opening every version shares, and a line of its own.
const text = (n: number) => `The same opening.\n\nLine ${n}.`;

/// Draws the section's earlier versions, its reads of a page and of a version counted.
function draw(): { el: HTMLElement; pages: (number | undefined)[]; texts: number[] } {
  const pages: (number | undefined)[] = [];
  const texts: number[] = [];
  const reader = {
    versions: (_block: string, before: number | undefined) => {
      pages.push(before);
      return Promise.resolve(versionsPartOf(VERSIONS, before));
    },
    version: (_block: string, n: number) => {
      texts.push(n);
      return Promise.resolve(text(n));
    },
  } as unknown as Reader;
  const el = document.createElement('div');
  document.body.append(el);
  root = createRoot(el);
  const r = root;
  const holding = VERSIONS.filter((v) => !v.empty);
  act(() =>
    r.render(
      <ItemTitlesProvider items={null}>
        <EarlierVersions block="plan" versions={holding} held={holding.length} reader={reader} />
      </ItemTitlesProvider>,
    ),
  );
  return { el, pages, texts };
}

const settle = async () => {
  for (let i = 0; i < 4; i += 1) await act(async () => undefined);
};

/// The numbers of the versions drawn, in the order drawn.
const drawn = (el: HTMLElement) =>
  [...el.querySelectorAll('.cw-version .status-line .mono')]
    .map((s) => s.textContent)
    .filter((t) => t !== null && /^v\d+$/.test(t))
    .map((t) => Number((t as string).slice(1)));

const button = (el: HTMLElement, words: string) =>
  [...el.querySelectorAll('button')].find((b) => b.textContent === words) as HTMLButtonElement;

describe("a section's earlier versions, read a page at a time", () => {
  it('counts every earlier version that holds something, and reads only what it draws and the version before it', async () => {
    const { el, pages, texts } = draw();
    expect(pages).toEqual([]);
    await act(async () => button(el, VERSION_WORDS.earlier(29)).click());
    await settle();
    expect(drawn(el)).toEqual([30, 29, 28, 27, 26, 25, 24, 23, 22, 21]);
    // The first page and the one past it, each read once, and the content of their versions alone.
    expect(pages).toEqual([31, 21]);
    expect(texts).toHaveLength(20);
    // Each drawn is lit against the one before it, the oldest against the version of the page past it.
    const lit = [...el.querySelectorAll('.cw-version')].map((v) => v.querySelector('[data-edit]')?.textContent);
    expect(lit).toEqual(drawn(el).map((n) => `Line ${n}.`));
    await act(async () => button(el, PART_WORDS.earlier(10)).click());
    await settle();
    // The fifteenth holds nothing, and is neither drawn nor counted.
    expect(drawn(el)).toEqual([30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 14, 13, 12, 11, 10]);
    expect(pages).toEqual([31, 21, 10]);
    expect(button(el, PART_WORDS.earlier(9))).toBeDefined();
    await act(async () => button(el, PART_WORDS.earlier(9)).click());
    await settle();
    expect(drawn(el)).toHaveLength(29);
    expect(drawn(el).at(-1)).toBe(1);
    // Every page was read already: none is read again, and none is left a press away.
    expect(pages).toEqual([31, 21, 10]);
    expect([...el.querySelectorAll('button')].map((b) => b.textContent)).toEqual([VERSION_WORDS.hide]);
  });
});
