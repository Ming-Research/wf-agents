// The bar's engine part while works are let through the pause of everything, in a real browser (Chromium): its state, Start
// all, Pause all, Keep warm and the slots stand in one row in the width of the window the page lays out for, none over
// another, and the two buttons look as every button the owner can press does. What the part says and does is the
// stand-in's test (`Engine.dom.test.tsx`); layout and the look are the browser's own.

import './styles/tokens.css';
import './styles/parts.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { Engine } from './Engine';
import type { Engine as EngineState } from './works-api';
import { fixtureItems } from './works/fixtures';
import { type Source, SourceContext } from './works/source';

const WINDOW = 1280;

describe("the bar's engine part with works let through the pause of everything", () => {
  let host: HTMLDivElement;
  let root: Root;
  beforeEach(() => {
    host = document.createElement('div');
    host.style.width = `${WINDOW}px`;
    document.body.append(host);
    root = createRoot(host);
  });
  afterEach(() => {
    root.unmount();
    host.remove();
  });

  const draw = (engine: EngineState) => {
    const source = {
      loadEngine: async () => engine,
      actOnEngine: async () => null,
      changes: () => () => undefined,
    } as unknown as Source;
    flushSync(() =>
      root.render(
        <SourceContext.Provider value={source}>
          <Engine items={fixtureItems()} failed={null} />
        </SourceContext.Provider>,
      ),
    );
  };

  it('stands in one row that fits the window, with Start all and Pause all side by side in one look', async () => {
    draw({
      slots: 3,
      taken: 1,
      paused: {
        since: 1,
        by: 'owner',
        letThrough: [
          { work: 46, title: 'Greet the user' },
          { work: 51, title: 'Fix the list' },
        ],
      },
      keepWarm: true,
    });
    await expect.poll(() => host.querySelector('.engine-words')?.textContent ?? '').toMatch(/^Paused by you, 2 let through/);

    const engine = host.querySelector<HTMLElement>('.engine')!;
    const boxes = [...engine.children].map((part) => part.getBoundingClientRect());
    expect(boxes.length).toBe(5);
    // One row: the middle of each part lies within the height of the tallest.
    const row = Math.max(...boxes.map((box) => box.height));
    const middles = boxes.map((box) => box.top + box.height / 2);
    expect(Math.max(...middles) - Math.min(...middles)).toBeLessThan(row / 2);
    // None over another, and the whole row inside the window.
    for (let at = 1; at < boxes.length; at += 1) {
      expect(boxes[at].left).toBeGreaterThanOrEqual(boxes[at - 1].right - 0.5);
    }
    expect(boxes[0].left).toBeGreaterThanOrEqual(0);
    expect(boxes[boxes.length - 1].right).toBeLessThanOrEqual(host.getBoundingClientRect().right + 0.5);

    const named = (words: string) => [...engine.querySelectorAll('button')].find((b) => b.textContent === words);
    const startAll = named('Start all')!;
    const pauseAll = named('Pause all')!;
    expect(startAll.compareDocumentPosition(pauseAll) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    const look = (button: Element) => {
      const style = getComputedStyle(button);
      return { edge: style.borderTopColor, words: style.color, size: style.fontSize, hand: style.cursor };
    };
    expect(look(pauseAll)).toEqual(look(startAll));
    expect(look(startAll).hand).toBe('pointer');
  });
});
