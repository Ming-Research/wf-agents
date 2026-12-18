// Where the item's window of the console is scrolled, in a real browser (Chromium) with the console drawn round it:
// going back to the console from a link or a view the owner left it for brings the window to where it was scrolled,
// whether the console was kept hidden meanwhile or the page was read again, and an item chosen in the tree opens at its
// top. The window alone, with no console round it, is in `place.browser.test.tsx`. Drawing the console takes about a
// second in a browser, so the nightly group of the console's browser tests holds this file.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { ConsolePage } from './index';
import { repliesSource } from './replies.fixtures';

describe('the place of the item window as the console draws it', () => {
  let container: HTMLDivElement;
  let root: Root;
  const source = repliesSource().source;
  /// The console shown for item 1, whose request and first message to the owner are each longer than the window.
  const show = (active = true) => {
    container.hidden = !active;
    container.style.display = active ? 'flex' : 'none';
    root.render(<ConsolePage source={source} named={1} active={active} />);
  };
  const pane = () => container.querySelector<HTMLElement>('.cw-inner');
  const scrolled = () => pane()?.scrollTop ?? Number.NaN;
  /// Waits until the window holds the item's request and its conversation both. Where the conversation is drawn first,
  /// the request comes in above the place scrolled to, and the browser moves the place down with what stood there.
  const whole = () =>
    expect.poll(() =>
      (container.textContent ?? '').includes('Line 120 of a request')
      && container.querySelector('.cw-message[data-talk]:not(.cw-message-owner)') !== null).toBe(true);
  /// Two frames: what the browser says of a scroll it says in the next frame.
  const frames = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
  /// Waits until the window holds the long reply, scrolls it to `top` and waits until the page has been told of it.
  const scrollTo = async (top: number) => {
    await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(top);
    (pane() as HTMLElement).scrollTop = top;
    await expect.poll(scrolled).toBe(top);
    await frames();
  };
  /// The page is left, as for a link to another site: what the place waits for is written now.
  const leave = () => window.dispatchEvent(new Event('pagehide'));
  const kept = () => (window.history.state as { window?: { top?: number } } | null)?.window?.top;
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

  it('comes back to where it was scrolled when the page is read again, as after going back from a page of another site, and when the console was hidden for another view and shown again by going back', async () => {
    show();
    await whole();
    await scrollTo(600);
    leave();
    expect(kept()).toBe(600);
    root.unmount();
    container.replaceChildren();
    root = createRoot(container);
    show();
    await expect.poll(scrolled).toBe(600);
    window.location.hash = '#/works';
    show(false);
    await back();
    show();
    await expect.poll(scrolled).toBe(600);
  });

  it('opens at its top an item chosen in the tree, which replaces the address and so holds no place', async () => {
    show();
    await whole();
    await scrollTo(600);
    leave();
    expect(kept()).toBe(600);
    root.render(<ConsolePage source={source} named={7} />);
    await expect.poll(() => window.location.hash).toBe('#/console/items/7');
    expect((window.history.state as { window?: unknown } | null)?.window).toBeUndefined();
    // The window is the new item's once its name stands in the head, and drawn once its message to the owner does.
    await expect.poll(() => container.querySelector('.drawer-id')?.textContent).toBe('#7');
    await expect.poll(() => container.querySelector('.cw-message[data-talk]:not(.cw-message-owner)') !== null).toBe(true);
    expect(scrolled()).toBe(0);
  });

  it('keeps the place of a window scrolled before the item\'s conversation is read, and brings it back once the conversation is read', async () => {
    let release: () => void = () => undefined;
    const held = new Promise<void>((done) => (release = done));
    const slow = { ...source, loadTalk: async (item: number) => (await held, source.loadTalk(item)) };
    container.hidden = false;
    root.render(<ConsolePage source={slow} named={1} active />);
    await scrollTo(600);
    // The conversation is not read yet, and the page is left: the place is written now.
    leave();
    expect(kept()).toBe(600);
    release();
    await expect.poll(() => container.querySelector('.cw-message[data-talk]:not(.cw-message-owner)') !== null).toBe(true);
    await frames();
    expect(scrolled()).toBe(600);
    expect(kept()).toBe(600);
  });
});
