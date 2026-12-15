// The rounds under way of the System view drawn in a real browser (Chromium), whose layout is its own: the table of what
// each round's calls have come to has ten columns, five of them figures with their lines beside them, and no head or
// figure may be cut at its cell's edge or stand wider than the window, as a table squeezed until it cannot be read would
// be (principle `room-goes-to-content`). A stand-in for the browser has no layout, so only here can a cell cut at its
// edge, or a table wider than its window, be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { Line } from '../works-api';
import { fixtureCopies, fixtureItems } from '../works/fixtures';
import type { Figure } from './api';
import { fixtureUnderWay } from './fixtures';
import { NowPart } from './SystemView';

describe('the rounds under way of the System view', () => {
  let host: HTMLDivElement;
  afterEach(() => host.remove());

  /// The part drawn in a host of this width, the round under way with the widest figures its columns hold: a prompt of
  /// millions of tokens, and each figure past a line.
  function drawn(width: number) {
    host = document.createElement('div');
    host.style.width = `${width}px`;
    document.body.append(host);
    const line = (value: number): Line => ({ value, samples: 12, scope: 'cell' });
    const past = (value: number, on: number): Figure => ({ value, line: line(on), past: true });
    const going = fixtureUnderWay().map((g, n) =>
      n === 0
        ? {
            ...g,
            context: 1_234_000,
            added: past(196_000, 160_000),
            perCall: past(18_000, 15_000),
            perThousandChars: past(12_000, 5_000),
            cost: past(1_240_000, 900_000),
          }
        : g,
    );
    const root = createRoot(host);
    flushSync(() =>
      root.render(
        <NowPart
          items={fixtureItems()}
          engine={null}
          copies={fixtureCopies()}
          copiesFailed={null}
          system={null}
          going={going}
        />,
      ),
    );
    return root;
  }

  it('lays the table of the rounds under way inside the window, with each head and each figure with its line whole', () => {
    const root = drawn(1100);
    const table = [...host.querySelectorAll<HTMLTableElement>('table.view-table')].find((t) =>
      [...t.querySelectorAll('thead th')].some((th) => th.textContent === 'Context'),
    );
    expect(table, 'the table of the rounds under way is drawn').toBeDefined();
    const heads = [...table!.querySelectorAll('thead th')].map((th) => th.textContent);
    expect(heads.slice(-5)).toEqual(['Context', 'Added', 'Per call', 'Per 1k characters', 'Cost']);
    expect(table!.scrollWidth, 'the table fits the window').toBeLessThanOrEqual(host.clientWidth);
    for (const cell of table!.querySelectorAll<HTMLElement>('th, td')) {
      expect(cell.scrollWidth, `the cell "${cell.textContent}" is cut at its edge`).toBeLessThanOrEqual(cell.clientWidth);
    }
    // A figure with its line stands on one line: a number is read whole, not broken from the line beside it.
    const figures = [...table!.querySelectorAll<HTMLElement>('tbody td.num > span')].filter((s) =>
      s.textContent?.includes(' of '),
    );
    expect(figures.map((f) => f.textContent)).toEqual(['196k of 160k', '18k of 15k', '12k of 5.0k', '$1.24 of $0.90']);
    for (const figure of figures) {
      const lineHeight = 1.8 * parseFloat(getComputedStyle(figure).fontSize);
      expect(
        figure.getBoundingClientRect().height,
        `the figure "${figure.textContent}" is broken across lines`,
      ).toBeLessThan(lineHeight);
    }
    root.unmount();
  });

  it('says who can end each reason in a mixed wait list', () => {
    host = document.createElement('div');
    document.body.append(host);
    const root = createRoot(host);
    const items = fixtureItems();
    const first = items.items[0]!;
    const work = {
      ...first.work,
      state: 'owner' as const,
      waits: [
        { key: 'hold', why: 'May it merge?', ends: { kind: 'answer' as const, question: 'hold_before_merge', version: 1 } },
        { key: 'approach', why: 'Which approach?', architect: 'trial', ends: { kind: 'answer' as const, question: 'approach', version: 1 } },
      ],
    };
    try {
      flushSync(() =>
        root.render(
          <NowPart
            items={{ ...items, items: [{ ...first, work }] }}
            engine={null}
            copies={fixtureCopies()}
            copiesFailed={null}
            system={null}
            going={[]}
          />,
        ),
      );
      const tile = [...host.querySelectorAll<HTMLButtonElement>('button.tile')].find((t) => t.textContent?.includes('things wait'));
      expect(tile).toBeDefined();
      flushSync(() => tile?.click());
      const line = host.querySelector('tbody')?.textContent;
      expect(line).toContain('May it merge? Waiting for the owner.');
      expect(line).toContain('Which approach? Waiting for the owner or the architect of trial.');
      expect(line?.match(/May it merge\?/g)).toHaveLength(1);
      expect(line?.match(/Which approach\?/g)).toHaveLength(1);
    } finally {
      root.unmount();
    }
  });
});
