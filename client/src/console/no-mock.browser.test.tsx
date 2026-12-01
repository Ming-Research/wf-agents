// The console, drawn as the page built into the program draws it, calls no function of the made-up contents
// (`mock.ts`): the page shows only the engine's data, and every call into the made-up contents stands behind the
// address that asks for them. Every function the module exports is wrapped here to keep its calls, and the console is
// opened, as an address names it, at an item that has items under it and whose work the card does not draw, which the
// item's line once marked as a goal by a rule of the made-up contents.

import '../styles/tokens.css';
import '../styles/parts.css';

import { createRoot } from 'react-dom/client';
import { describe, expect, it, vi } from 'vitest';

import { mocksShown } from '../mock-data';
import { fixtureSource } from './fixtures';
import { ConsolePage } from './index';
import * as mock from './mock';

// Every export is a spy that calls the original, so a file that runs after this one in the same browser session meets
// contents that behave as before. A factory that wrapped each export by hand was left registered for the files after
// it, and `vitest list` then failed to import them ("Mock ... wasn't registered").
vi.mock('./mock', { spy: true });

describe('the console page, where the address does not ask for the made-up contents', () => {
  it('calls no function of the made-up contents and draws no Goal on the line of an item with items under it and no work drawn', async () => {
    expect(mocksShown()).toBe(false);
    const wrapped = Object.values(mock).filter((v) => vi.isMockFunction(v));
    expect(wrapped.length).toBeGreaterThan(0);
    const container = document.createElement('div');
    container.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(container);
    const root = createRoot(container);
    // Item 26 of the made-up items stands over three items and its work has not begun, so the card draws none.
    root.render(<ConsolePage source={fixtureSource()} named={26} />);
    try {
      await expect.poll(() => container.querySelector('.drawer-title')?.textContent ?? null).toBe(
        'Fold the items under an item',
      );
      await expect.poll(() => container.querySelector('.cw-item .status-line')?.textContent ?? '').toContain('Added');
      expect(container.querySelector('aside.cw')?.textContent).not.toContain('Goal');
      expect(wrapped.flatMap((f) => (f as ReturnType<typeof vi.fn>).mock.calls)).toEqual([]);
    } finally {
      root.unmount();
      container.remove();
    }
  });
});
