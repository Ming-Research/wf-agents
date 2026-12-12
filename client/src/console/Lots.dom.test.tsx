// @vitest-environment happy-dom
import '../dom-setup';

// The lots of a work in its window (`Lots.tsx`): nothing for a work in none; the lot it is in now, with no verdict yet, in
// a line of its own; each verdict the check took, the latest first, with the works in the order their commits are made,
// a word of what it says of each, and how many commits were judged to find the red one; the red work named and the others said to stay
// where a lot failed; and the verdicts past the first five a press away. Fails where a lot with no verdict is drawn as a
// verdict, a work of a red lot is said to have passed, or every verdict is drawn at once.

import { act } from 'react';
import { type Root, createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { LotVerdict, WorkPage } from '../works-api';
import { fixtureWork } from '../works/fixtures';
import { LOT_WORDS, PART_WORDS, SHARE_NAMES, SHARE_WORDS, WINDOW_SECTIONS } from '../works/words';
import { LotsPart, LOTS_SHOWN } from './Lots';

let root: Root | undefined;
afterEach(() => {
  if (root !== undefined) act(() => root?.unmount());
  root = undefined;
  document.body.innerHTML = '';
  localStorage.clear();
});

const HOUR = 3_600_000;

/// A verdict on the lot of the works 5, 6 and 7, taken `n` hours ago.
const verdict = (n: number, result: LotVerdict['result'], steps = 0): LotVerdict => {
  const share = (work: number): LotVerdict['works'][number]['share'] =>
    result.kind === 'failed' ? (result.red === work ? 'failed' : 'waits') : result.kind;
  return {
    run: 100 - n,
    at: 1000 - n,
    time: Date.now() - n * HOUR,
    works: [5, 6, 7].map((work) => ({ work, share: share(work) })),
    result,
    steps,
  };
};

/// Draws the part of a page that holds these lots and this lot now.
function draw(lots: LotVerdict[], lotNow: WorkPage['lotNow'] = null): HTMLElement {
  const el = document.createElement('div');
  document.body.append(el);
  root = createRoot(el);
  const page: WorkPage = { ...fixtureWork(41), lots, lotNow };
  act(() => root?.render(<LotsPart page={page} shut={false} onTurn={() => undefined} />));
  return el;
}

const rows = (el: HTMLElement) => [...el.querySelectorAll('tbody tr')];
const cells = (row: Element) => [...row.querySelectorAll('td')].map((td) => td.textContent);

describe("a work's lots in its window", () => {
  it('draws nothing for a work that was in no lot', () => {
    expect(draw([]).textContent).toBe('');
  });

  it('says the lot the work is in now in a line of its own, and no verdict for it', () => {
    const el = draw([], { works: [5, 6, 7], since: Date.now() - 2 * 60_000 });
    expect(el.querySelector('[data-lot-now]')?.textContent).toBe(LOT_WORDS.now([5, 6, 7], '2m'));
    expect(rows(el)).toHaveLength(0);
  });

  it('draws each verdict with its works, a word of what it says of each, and the steps, the red work named and the others staying', () => {
    const el = draw([verdict(1, { kind: 'failed', red: 6 }, 2), verdict(2, { kind: 'held' }), verdict(3, { kind: 'passed' })]);
    expect(el.textContent).toContain(WINDOW_SECTIONS.lots);
    const read = rows(el).map(cells);
    expect(read).toEqual([
      ['1h', 'W5 stays; W6 red, sent back; W7 stays', '2'],
      ['2h', 'W5 waits for main; W6 waits for main; W7 waits for main', '0'],
      ['3h', 'W5 passed; W6 passed; W7 passed', '0'],
    ]);
    // Each work says on pointing at it what the verdict says of it: the red one failed, the others stay.
    const first = [...rows(el)[0].querySelectorAll('td:nth-child(2) > span')].map((s) => s.getAttribute('title'));
    expect(first).toEqual([SHARE_WORDS.waits, SHARE_WORDS.failed, SHARE_WORDS.waits]);
    expect(SHARE_NAMES.failed).toContain('red');
    // Each work is a link to it.
    expect([...rows(el)[0].querySelectorAll('a')].map((a) => a.getAttribute('href'))).toEqual([
      '#/works/5',
      '#/works/6',
      '#/works/7',
    ]);
  });

  it('draws the first five verdicts and the rest at a press', () => {
    const lots = Array.from({ length: LOTS_SHOWN + 2 }, (_, i) => verdict(i + 1, { kind: 'passed' }));
    const el = draw(lots);
    expect(rows(el)).toHaveLength(LOTS_SHOWN);
    const press = [...el.querySelectorAll('button')].find((b) => b.textContent === PART_WORDS.earlier(2));
    expect(press).toBeDefined();
    act(() => press?.click());
    expect(rows(el)).toHaveLength(LOTS_SHOWN + 2);
  });
});
