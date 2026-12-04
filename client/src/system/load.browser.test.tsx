// The Load part of the System view drawn in a real browser (Chromium), whose layout is its own: its five tiles stay inside
// the window, and its two tables, each cell on one line, fit it with no cell cut at its edge, as a table squeezed until
// it cannot be read would be (principle `room-goes-to-content`). A stand-in for the browser has no layout, so only here
// can a cell cut at its edge, or a table wider than its window, be seen.

import '../styles/tokens.css';
import '../styles/parts.css';
import '../styles/system.css';

import { flushSync } from 'react-dom';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { fixtureSystem } from './fixtures';
import { LoadPart } from './LoadPart';

describe('the Load part of the System view', () => {
  let host: HTMLDivElement;
  afterEach(() => host.remove());

  it('keeps its tiles inside the window and lays its day table and its routes across it with no cell cut at its edge', () => {
    host = document.createElement('div');
    host.style.width = '1100px';
    document.body.append(host);
    const root = createRoot(host);
    flushSync(() => root.render(<LoadPart s={fixtureSystem([Date.now()])} />));
    const room = host.getBoundingClientRect();
    const tiles = [...host.querySelectorAll<HTMLElement>('.tile')];
    expect(tiles).toHaveLength(5);
    for (const tile of tiles) {
      const box = tile.getBoundingClientRect();
      expect(box.left, `the tile "${tile.textContent}" begins inside the window`).toBeGreaterThanOrEqual(room.left);
      expect(box.right, `the tile "${tile.textContent}" ends inside the window`).toBeLessThanOrEqual(room.right);
    }
    // The routes unfold under the tiles, so that both tables are in the window together.
    flushSync(() => tiles[4].click());
    const tables = [...host.querySelectorAll<HTMLTableElement>('table.view-table')];
    expect(tables.map((table) => table.querySelectorAll('thead th').length)).toEqual([6, 9]);
    for (const table of tables) {
      expect(table.scrollWidth, 'the table fits the window').toBeLessThanOrEqual(host.clientWidth);
      for (const cell of table.querySelectorAll<HTMLElement>('td')) {
        expect(cell.scrollWidth, `the cell "${cell.textContent}" is cut at its edge`).toBeLessThanOrEqual(cell.clientWidth);
      }
    }
    flushSync(() => root.unmount());
  });
});
