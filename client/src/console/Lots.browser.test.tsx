// The lots of a work in its window, in a real browser (Chromium): each cell of the table stays on one line, cut at the
// edge of its column, so that many works do not wrap the row; each work's link is in the link colour and is not cut
// from the row; and what is cut is whole on pointing at it. Layout is what only a browser works out.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/settings.css';
import '../styles/system.css';
import '../styles/works.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { LotVerdict } from '../works-api';
import { fixtureWork } from '../works/fixtures';
import { SHARE_WORDS } from '../works/words';
import { LotsPart } from './Lots';

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
  host = null;
  localStorage.clear();
});

/// A red lot of the works 5 to 9 whose fourth work is red, taken a few minutes ago.
const red: LotVerdict = {
  run: 7,
  at: 70,
  time: Date.now() - 5 * 60_000,
  works: [5, 6, 7, 8, 9].map((work) => ({ work, share: work === 8 ? 'failed' : 'waits' })),
  result: { kind: 'failed', red: 8 },
  steps: 3,
};

/// The part drawn in a box `width` pixels wide.
function draw(width: number): HTMLElement {
  host = document.createElement('div');
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  const page = { ...fixtureWork(41), lots: [red], lotNow: null };
  flushSync(() => root?.render(<LotsPart page={page} shut={false} onTurn={() => undefined} />));
  return host;
}

describe("a work's lots, drawn", () => {
  // Fails where the result wraps: the row is then taller than a row of one line.
  it('keeps each cell of a verdict on one line even where the window is narrow', () => {
    const el = draw(280);
    const cells = [...el.querySelectorAll<HTMLElement>('tbody td')];
    expect(cells).toHaveLength(3);
    for (const cell of cells) {
      const style = getComputedStyle(cell);
      expect(style.whiteSpace, cell.textContent ?? '').toBe('nowrap');
    }
    const row = el.querySelector('tbody tr') as HTMLElement;
    // A row of one line is not as tall as two lines of its text.
    const size = parseFloat(getComputedStyle(row.querySelector('td') as HTMLElement).fontSize);
    expect(row.getBoundingClientRect().height).toBeLessThan(size * 3);
  });

  it('says what the verdict says of a work on pointing at it, where the cell is cut', () => {
    const el = draw(280);
    const works = [...el.querySelectorAll<HTMLElement>('tbody td:nth-child(2) > span')];
    expect(works.map((w) => w.title)).toEqual([
      SHARE_WORDS.waits,
      SHARE_WORDS.waits,
      SHARE_WORDS.waits,
      SHARE_WORDS.failed,
      SHARE_WORDS.waits,
    ]);
    // The cell is cut at its edge where the works do not fit it, and the cell holds all of them.
    const cell = el.querySelector<HTMLElement>('tbody td:nth-child(2)') as HTMLElement;
    expect(cell.scrollWidth).toBeGreaterThan(cell.clientWidth);
    expect(cell.textContent).toContain('W8 red, sent back');
  });

  it('draws each work as a link in the link colour', () => {
    const el = draw(600);
    const links = [...el.querySelectorAll<HTMLAnchorElement>('tbody a')];
    expect(links.map((a) => a.textContent)).toEqual(['W5', 'W6', 'W7', 'W8', 'W9']);
    const colours = new Set(links.map((a) => getComputedStyle(a).color));
    expect(colours.size).toBe(1);
    expect(colours.values().next().value).not.toBe(getComputedStyle(el).color);
  });
});
