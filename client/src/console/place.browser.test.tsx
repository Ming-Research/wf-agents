// Where a window of the page is scrolled, in a real browser (Chromium), where the window's height and scroll are the
// browser's own, with no console drawn round it: the window keeps its place in the history record and brings it back on
// going back to the record, and a place kept for one item is not taken to another. The same as the console draws it is
// in `place-in-console.browser.test.tsx`, which the nightly group of the console's browser tests holds.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRef } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { Drawer } from '../parts';
import { WRITE_AFTER_MS } from '../place';

describe('the place of a window of the page', () => {
  let container: HTMLDivElement;
  let root: Root;
  /// Only the window, with something tall in it and what it shows given at once.
  const bare = (shows?: string) =>
    root.render(
      <Drawer open onToggle={() => undefined} panel={createRef()} label="w" hide="h" show="s" widthKey="place-test" shows={shows}>
        <div style={{ height: 5000 }} />
      </Drawer>,
    );
  const pane = () => container.querySelector<HTMLElement>('.cw-inner');
  const scrolled = () => pane()?.scrollTop ?? Number.NaN;
  /// Two frames: what the browser says of a scroll it says in the next frame.
  const frames = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
  /// Waits until the window holds what is tall, scrolls it to `top` and waits until the page has been told of it.
  const scrollTo = async (top: number) => {
    await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(top);
    (pane() as HTMLElement).scrollTop = top;
    await expect.poll(scrolled).toBe(top);
    await frames();
  };
  /// The page is left, as for a link to another site: what the place waits for is written now.
  const leave = () => window.dispatchEvent(new Event('pagehide'));
  const back = () =>
    new Promise<void>((done) => {
      window.addEventListener('hashchange', () => done(), { once: true });
      window.history.back();
    });
  beforeEach(() => {
    localStorage.clear();
    window.history.replaceState(null, '', '#/console/items/1');
    container = document.createElement('div');
    container.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(container);
    root = createRoot(container);
  });
  afterEach(() => {
    root.unmount();
    container.remove();
    window.history.replaceState(null, '', '#');
  });

  it('keeps the place of the record it was scrolled in when a link of the window leads to another record, and brings it back on going back to it', async () => {
    bare('1');
    await scrollTo(600);
    const link = document.createElement('a');
    link.href = '#/console/items/7';
    (pane() as HTMLElement).append(link);
    link.click();
    await expect.poll(() => window.location.hash).toBe('#/console/items/7');
    (pane() as HTMLElement).scrollTop = 100;
    await expect.poll(scrolled).toBe(100);
    await back();
    await expect.poll(scrolled).toBe(600);
  });

  it('brings a place deeper than the window to the end of the window and does not move the window again as it grows', async () => {
    window.history.replaceState({ window: { shows: '1', top: 99_999 } }, '', '#/console/items/1');
    bare('1');
    const room = () => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0);
    await expect.poll(room).toBeGreaterThan(600);
    await expect.poll(() => scrolled() > 0 && scrolled() === room()).toBe(true);
    const end = scrolled();
    const more = document.createElement('div');
    more.style.height = '3000px';
    (pane() as HTMLElement).append(more);
    await expect.poll(room).toBeGreaterThan(end + 2000);
    await new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
    expect(scrolled()).toBe(end);
  });

  it('writes the place once after each stop of scrolling, not at each scroll', async () => {
    bare('1');
    await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(1200);
    const writes: unknown[] = [];
    const replace = window.history.replaceState.bind(window.history);
    window.history.replaceState = (state: unknown, ...rest: [string, (string | URL | null)?]) => {
      writes.push(state);
      replace(state, ...rest);
    };
    // The page's wait is a timer, which the test holds, so that no real time is spent and a slow machine changes
    // nothing. What follows up to the end of the `try` runs in one task: the browser tells the scrolls it was given in
    // a later frame, after it, and so moves no timer of the page meanwhile.
    vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] });
    const wait = (ms: number) => vi.advanceTimersByTime(ms);
    const told = (top: number) => {
      (pane() as HTMLElement).scrollTop = top;
      pane()?.dispatchEvent(new Event('scroll'));
    };
    try {
      // Two scrolls a little under the wait apart: the wait runs from the last, so nothing is written a whole wait
      // after the first, and nothing at either scroll.
      told(300);
      wait(WRITE_AFTER_MS - 50);
      told(600);
      wait(WRITE_AFTER_MS - 1);
      expect(writes).toEqual([]);
      wait(1);
      expect(writes).toEqual([{ window: { shows: '1', top: 600 } }]);
      // A stop of its own, after the first, is written once more.
      told(900);
      wait(WRITE_AFTER_MS);
      expect(writes).toEqual([{ window: { shows: '1', top: 600 } }, { window: { shows: '1', top: 900 } }]);
    } finally {
      vi.useRealTimers();
      window.history.replaceState = replace;
    }
  });

  it('writes no place into a record the owner moved on to before the place was written', async () => {
    bare('1');
    await scrollTo(600);
    // A scroll is told and the owner moves on before the wait is out; the page is left at once, which writes what waits.
    (pane() as HTMLElement).scrollTop = 700;
    pane()?.dispatchEvent(new Event('scroll'));
    window.location.hash = '#/works';
    leave();
    expect(window.history.state).toBeNull();
  });

  it('keeps nothing of a window that is given nothing it shows, as one whose content is still being read', async () => {
    const writes: unknown[] = [];
    const replace = window.history.replaceState.bind(window.history);
    window.history.replaceState = (state: unknown, ...rest: [string, (string | URL | null)?]) => {
      writes.push(state);
      replace(state, ...rest);
    };
    try {
      bare(undefined);
      await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(600);
      (pane() as HTMLElement).scrollTop = 600;
      await expect.poll(scrolled).toBe(600);
      // The scroll is told, and the page is left, at once: a window that kept its place would write it now.
      pane()?.dispatchEvent(new Event('scroll'));
      leave();
      expect(writes).toEqual([]);
    } finally {
      window.history.replaceState = replace;
    }
  });

  it('does not take a place kept for one item to the window of another', async () => {
    window.history.replaceState({ window: { shows: '1', top: 600 } }, '', '#/console/items/7');
    bare('7');
    await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(600);
    await frames();
    expect(scrolled()).toBe(0);
  });
});
