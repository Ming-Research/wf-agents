// The bar's engine part in a real browser (Chromium), where the page's styles apply, drawn as the engine stands after a
// restart: the engine paused the works that were going on, the owner let one on, and the others stand paused together. It
// shows both Pause all and Start all, the dot in the red of what waits for the owner, and how many stand paused, all in
// one row that fits the window, with the two buttons looking alike (principle buttons-look-alike). Layout is the
// browser's own, which happy-dom does not have, so the row and its fit are measured here.

import './styles/tokens.css';
import './styles/parts.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Engine } from './Engine';
import type { Engine as EngineState } from './works-api';
import { fixtureItems } from './works/fixtures';
import { type Source, SourceContext } from './works/source';

let host: HTMLDivElement | undefined;
let root: Root | undefined;
afterEach(() => {
  root?.unmount();
  host?.remove();
  host = undefined;
  root = undefined;
});

/// What a named value of the page comes to as a style, as the browser computes it: a probe takes the property from the
/// value, so that the test does not write the value out again.
function named(property: string, value: string): string {
  const probe = document.createElement('div');
  probe.style.setProperty(property, value);
  document.body.append(probe);
  const computed = getComputedStyle(probe).getPropertyValue(property);
  probe.remove();
  return computed;
}

/// The bar's engine part, in a bar this wide, on an engine that stands so.
async function drawn(engine: EngineState, width: number): Promise<HTMLElement> {
  const source = {
    loadEngine: async () => engine,
    actOnEngine: async () => null,
    changes: () => () => undefined,
  } as unknown as Source;
  host = document.createElement('div');
  host.className = 'bar';
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  const r = root;
  flushSync(() =>
    r.render(
      <SourceContext.Provider value={source}>
        <Engine items={fixtureItems()} failed={null} />
      </SourceContext.Provider>,
    ),
  );
  await expect.poll(() => host?.querySelectorAll('.engine button').length ?? 0).toBeGreaterThan(0);
  return host.querySelector('.engine') as HTMLElement;
}

describe("the bar's engine part with works stopped together and one let on", () => {
  const after: EngineState = {
    slots: 3,
    taken: 1,
    going: 1,
    pausedTogether: { byOwner: 0, byEngine: 93, since: 1_700_000_000_000 },
    keepWarm: true,
  };

  it('stands in one row that fits a window of a thousand pixels, with Pause all and Start all side by side and looking alike', async () => {
    const engine = await drawn(after, 1000);
    const bar = (host as HTMLElement).getBoundingClientRect();
    const mine = engine.getBoundingClientRect();
    const allButtons = [...engine.querySelectorAll('button')].filter((b) => /all$/.test(b.textContent ?? ''));
    expect(allButtons.map((b) => b.textContent)).toEqual(['Pause all', 'Start all']);
    // Everything of the part stands in one row: each part's middle is at the part's own middle, to a pixel.
    const middle = mine.top + mine.height / 2;
    for (const part of engine.children) {
      const r = part.getBoundingClientRect();
      expect(Math.abs(r.top + r.height / 2 - middle), part.className).toBeLessThanOrEqual(1);
    }
    // And all of it stands within the bar, none of it laid over another part.
    expect(mine.right).toBeLessThanOrEqual(bar.right + 0.5);
    const rects = [...engine.children].map((c) => c.getBoundingClientRect());
    for (let i = 1; i < rects.length; i += 1) expect(rects[i].left).toBeGreaterThanOrEqual(rects[i - 1].right - 0.5);
    // The two buttons are one look: the size, the corner, the type and the border.
    const [pause, start] = allButtons.map((b) => getComputedStyle(b));
    for (const property of ['height', 'borderRadius', 'fontSize', 'fontWeight', 'borderTopWidth', 'borderTopColor']) {
      expect(start.getPropertyValue(property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)), property).toBe(
        pause.getPropertyValue(property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)),
      );
    }
  });

  // The program the engine runs and since when stand in the same row, on one line, in the page's type for names and
  // values and the grey of what is only said (principle scarce-emphasis), and the row still fits the window with them.
  // The time is made from a local date, so that the test does not depend on the time zone.
  it('says the program the engine runs and since when in the same row, on one line, in mono type and grey', async () => {
    const program = '0.1.0 (23cde5e1f0a94b7c8d2e36a5b90f1c4d7e8a9b0c)';
    const since = new Date(2026, 10, 9, 14, 2, 31).getTime();
    const engine = await drawn({ ...after, running: { program, since } }, 1000);
    const words = [...engine.querySelectorAll('.muted.mono')].find((e) => e.textContent?.includes('since')) as HTMLElement;
    expect(words.textContent).toBe('0.1.0 (23cde5e) since 11-09 14:02');
    const style = getComputedStyle(words);
    expect(words.getBoundingClientRect().height).toBeLessThan(2 * parseFloat(style.lineHeight));
    expect(style.fontFamily).toBe(named('font-family', 'var(--mono)'));
    expect(style.color).toBe(named('color', 'var(--muted)'));
    // The row stands as it stood without them: one line, every part's middle at the row's, all within the bar.
    const bar = (host as HTMLElement).getBoundingClientRect();
    const mine = engine.getBoundingClientRect();
    const middle = mine.top + mine.height / 2;
    for (const part of engine.children) {
      const r = part.getBoundingClientRect();
      expect(Math.abs(r.top + r.height / 2 - middle), part.className).toBeLessThanOrEqual(1);
    }
    expect(mine.right).toBeLessThanOrEqual(bar.right + 0.5);
    const rects = [...engine.children].map((c) => c.getBoundingClientRect());
    for (let i = 1; i < rects.length; i += 1) expect(rects[i].left).toBeGreaterThanOrEqual(rects[i - 1].right - 0.5);
  });

  it("says how many stand paused together in the red of what waits for the owner while the engine's batch stands", async () => {
    const engine = await drawn(after, 1000);
    const words = engine.querySelector('.engine-words') as HTMLElement;
    const running = fixtureItems().items.filter((i) => i.work.now.kind === 'round').length;
    expect(words.textContent).toBe(`Running: ${running} ${running === 1 ? 'round' : 'rounds'}, 93 paused together`);
    // The words are on one line.
    expect(words.getBoundingClientRect().height).toBeLessThan(2 * parseFloat(getComputedStyle(words).lineHeight));
    const dot = getComputedStyle(engine.querySelector('.engine-dot') as HTMLElement);
    expect(dot.backgroundColor).toBe(named('background-color', 'var(--red)'));
    // Only the owner's own batch is the grey of their own pause.
    const owners = await (async () => {
      root?.unmount();
      host?.remove();
      return drawn({ ...after, pausedTogether: { byOwner: 93, byEngine: 0, since: 1_700_000_000_000 } }, 1000);
    })();
    const grey = getComputedStyle(owners.querySelector('.engine-dot') as HTMLElement);
    expect(grey.backgroundColor).toBe(named('background-color', 'var(--muted)'));
  });
});
