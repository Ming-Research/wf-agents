// @vitest-environment happy-dom
import '../dom-setup';

// A section's earlier versions, read from the engine a page at a time (`EarlierVersions`): the button counts every
// earlier version that holds something, the first press reads the first page and the one version before its oldest, so
// that the oldest drawn is lit against it, and each press under them reads and draws the next page, the content of
// each version read once. Fails where the versions are read one request each all at once, where a page is read ahead of
// what is drawn, where a version that holds nothing is drawn or counted, or where the oldest version drawn is not lit
// against the one before it.

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { ItemTitlesProvider } from '../itemNumbers';
import type { Version } from '../works-api';
import { versionsPartOf } from '../works/pages';
import { readerOf, type Source } from '../works/source';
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

/// Draws the section's earlier versions, read through the window's reader, which reads each version's content once; its
/// reads of a page, by the number asked below and how many, and of a version's content counted.
function draw(): { el: HTMLElement; pages: string[]; texts: number[] } {
  const pages: string[] = [];
  const texts: number[] = [];
  const source = {
    loadVersions: (_work: number, _block: string, before?: number, count?: number) => {
      pages.push(`${before} ${count ?? 'page'}`);
      return Promise.resolve(versionsPartOf(VERSIONS, before, count));
    },
    loadVersion: (_work: number, block: string, number: number) => {
      texts.push(number);
      return Promise.resolve({ block, number, content: text(number) });
    },
  } as unknown as Source;
  const reader = readerOf(source, 7);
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
    // The first page, and the one version before its oldest, each read once, and the content of those alone.
    expect(pages).toEqual(['31 page', '21 1']);
    expect(texts).toEqual([21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 20]);
    // Each drawn is lit against the one before it, the oldest against the version before the page.
    const lit = [...el.querySelectorAll('.cw-version')].map((v) => v.querySelector('[data-edit]')?.textContent);
    expect(lit).toEqual(drawn(el).map((n) => `Line ${n}.`));
    await act(async () => button(el, PART_WORDS.earlier(10)).click());
    await settle();
    // The fifteenth holds nothing, and is neither drawn nor counted; the twentieth was read already.
    expect(drawn(el)).toEqual([30, 29, 28, 27, 26, 25, 24, 23, 22, 21, 20, 19, 18, 17, 16, 14, 13, 12, 11, 10]);
    expect(pages).toEqual(['31 page', '21 1', '21 page', '10 1']);
    expect(texts.slice(11)).toEqual([10, 11, 12, 13, 14, 16, 17, 18, 19, 9]);
    await act(async () => button(el, PART_WORDS.earlier(9)).click());
    await settle();
    expect(drawn(el)).toHaveLength(29);
    expect(drawn(el).at(-1)).toBe(1);
    // The first version has none before it, so no version is read for it to be lit against, and none is left a press
    // away.
    expect(pages).toEqual(['31 page', '21 1', '21 page', '10 1', '10 page']);
    expect(texts).toHaveLength(29);
    expect([...el.querySelectorAll('button')].map((b) => b.textContent)).toEqual([VERSION_WORDS.hide]);
  });
});
