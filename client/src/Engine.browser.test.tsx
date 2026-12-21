// The bar's engine part in a real browser (Chromium), where the page's styles apply, drawn as the engine stands with
// only part of the items open, as the command line leaves it: it shows both Start and Stop, the dot in the green of
// what runs, and the items in flight, all in one row that fits the window, with the two buttons looking alike (principle
// buttons-look-alike). Layout is the browser's own, which happy-dom does not have, so the row and its fit are measured
// here.

import './styles/tokens.css';
import './styles/parts.css';

import { flushSync } from 'react-dom';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import { Engine } from './Engine';
import type { Changed, Engine as EngineState, Items } from './works-api';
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
async function drawn(engine: EngineState, width: number) {
  let notify: ((change: Changed) => void) | undefined;
  const source = {
    loadEngine: async () => engine,
    actOnEngine: async () => null,
    changes: (onChange: (change: Changed) => void) => {
      notify = onChange;
      return () => { notify = undefined; };
    },
  } as unknown as Source;
  host = document.createElement('div');
  host.className = 'bar';
  host.style.width = `${width}px`;
  document.body.append(host);
  root = createRoot(host);
  const r = root;
  const update = (items: Items) =>
    flushSync(() =>
      r.render(
        <SourceContext.Provider value={source}>
          <Engine items={items} failed={null} />
        </SourceContext.Provider>,
      ),
    );
  update(fixtureItems());
  await expect.poll(() => host?.querySelectorAll('.engine button').length ?? 0, { interval: 10 }).toBeGreaterThan(0);
  const read = (state: EngineState) => {
    engine = state;
    notify?.({ works: [1], items: false, copies: false, accounts: false, observations: false });
  };
  return { engine: host.querySelector('.engine') as HTMLElement, read };
}

describe("the bar's engine part", () => {
  const part: EngineState = {
    itemsInFlight: 1,
    slots: [{ project: 'wf', slots: 3, taken: 1 }],
    scope: { open: [12], whole: false },
    keepWarm: true,
    architectAnswers: false,
  };

  it('stands in one row that fits a window of a thousand pixels, with Start and Stop side by side and looking alike', async () => {
    const { engine } = await drawn(part, 1000);
    const bar = (host as HTMLElement).getBoundingClientRect();
    const mine = engine.getBoundingClientRect();
    const scopeButtons = [...engine.querySelectorAll('button')].filter((b) => /^(Start|Stop)$/.test(b.textContent ?? ''));
    expect(scopeButtons.map((b) => b.textContent)).toEqual(['Start', 'Stop']);
    // Everything of the part stands in one row: each part's middle is at the part's own middle, to a pixel.
    const middle = mine.top + mine.height / 2;
    for (const child of engine.children) {
      const r = child.getBoundingClientRect();
      expect(Math.abs(r.top + r.height / 2 - middle), child.className).toBeLessThanOrEqual(1);
    }
    // And all of it stands within the bar, none of it laid over another part.
    expect(mine.right).toBeLessThanOrEqual(bar.right + 0.5);
    const rects = [...engine.children].map((c) => c.getBoundingClientRect());
    for (let i = 1; i < rects.length; i += 1) expect(rects[i].left).toBeGreaterThanOrEqual(rects[i - 1].right - 0.5);
    // The two buttons are one look: the size, the corner, the type and the border.
    const [start, stop] = scopeButtons.map((b) => getComputedStyle(b));
    for (const property of ['height', 'borderRadius', 'fontSize', 'fontWeight', 'borderTopWidth', 'borderTopColor']) {
      expect(stop.getPropertyValue(property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)), property).toBe(
        start.getPropertyValue(property.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)),
      );
    }
  });

  it('says on one line that part runs with the items in flight, in green', async () => {
    const { engine } = await drawn(part, 1000);
    const words = engine.querySelector('.engine-words') as HTMLElement;
    expect(words.textContent).toBe('Running (part): 1/3');
    // The words are on one line.
    expect(words.getBoundingClientRect().height).toBeLessThan(2 * parseFloat(getComputedStyle(words).lineHeight));
    const dot = getComputedStyle(engine.querySelector('.engine-dot') as HTMLElement);
    expect(dot.backgroundColor).toBe(named('background-color', 'var(--green)'));
  });

  it('uses one count across a limit, a restart of work and Stop, even as the slots change hands', async () => {
    const open = {
      ...part,
      scope: { open: [1, 2], whole: true },
      slots: [{ project: 'a', slots: 30, taken: 30 }, { project: 'b', slots: 2, taken: 0 }],
      itemsInFlight: 0,
    };
    const { engine, read } = await drawn(open, 1000);
    const words = () => engine.querySelector('.engine-words')?.textContent;
    expect(words()).toBe('Running: 0/32');
    read({ ...open, itemsInFlight: 10 });
    await expect.poll(words, { interval: 10 }).toBe('Running: 10/32');
    const closed = {
      ...open,
      scope: { open: [], whole: false },
      slots: open.slots.map((s) => ({ ...s, taken: 0 })),
    };
    read({ ...closed, itemsInFlight: 10 });
    await expect.poll(words, { interval: 10 }).toBe('Stopping: 10/32');
    expect(engine.querySelector('.engine-dot-pausing')).not.toBeNull();
    read({ ...closed, itemsInFlight: 1 });
    await expect.poll(words, { interval: 10 }).toBe('Stopping: 1/32');
    read(closed);
    await expect.poll(words, { interval: 10 }).toBe('Stopped: 0/32');
    const grey = getComputedStyle(engine.querySelector('.engine-dot') as HTMLElement);
    expect(grey.backgroundColor).toBe(named('background-color', 'var(--muted)'));
  });
});
