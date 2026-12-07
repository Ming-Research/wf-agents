// What a page left open across an install of the engine does, in a real browser (Chromium) with the console drawn round
// the item's window: it sees that the engine serves a page of another entry and asks once for the page to be read
// again, and what the owner typed in a box of the window and where the window was scrolled are there again in the page
// read anew. The browser's reload would end the document the test runs in, so it is stood for by what it does to the
// page: the page is left (`pagehide`), and drawn anew from what the browser keeps across it, its storage and the
// history record. Drawing the console takes about a second in a browser, so the nightly group of the console's browser
// tests holds this file.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { type Served, reloadIfServedAnew } from '../served';
import { TALK_WORDS } from '../works/words';
import { ConsolePage } from './index';
import { repliesSource } from './replies.fixtures';

/// The HTML of a page whose entry module is `entry`, as the build writes `index.html`.
const page = (entry: string) =>
  `<!doctype html><html><head><script type="module" crossorigin src="${entry}"></script></head>` +
  `<body><div id="root"></div></body></html>`;

describe('a page left open across an install of the engine', () => {
  let container: HTMLDivElement;
  let root: Root;
  const source = repliesSource().source;
  /// The console shown for item 1, whose first reply is longer than the window.
  const show = () => root.render(<ConsolePage source={source} named={1} active />);
  const pane = () => container.querySelector<HTMLElement>('.cw-inner');
  const box = () => pane()?.querySelector('textarea') ?? null;
  const scrolled = () => pane()?.scrollTop ?? Number.NaN;
  /// The place of the window the history record holds.
  const kept = () => (window.history.state as { window?: { top?: number } } | null)?.window?.top;
  /// Two frames: what the browser says of a scroll it says in the next frame.
  const frames = () => new Promise<void>((done) => requestAnimationFrame(() => requestAnimationFrame(() => done())));
  /// Text set in the box as typing sets it: its value is the text, and the page is told by the `input` event it listens
  /// to.
  const type = (field: HTMLTextAreaElement, text: string) => {
    field.focus({ preventScroll: true });
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value')?.set?.call(field, text);
    field.dispatchEvent(new Event('input', { bubbles: true }));
  };
  beforeEach(() => {
    localStorage.clear();
    sessionStorage.clear();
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
    sessionStorage.clear();
  });

  it('is read again once where the engine serves a page of another entry, keeping what was typed and where its item window was', async () => {
    show();
    // The window keeps its place once it is drawn, its body and its talk read: a scroll before that is not kept.
    await expect.poll(() => container.querySelector('.cw-message[data-reply]') !== null).toBe(true);
    await expect.poll(() => pane()?.textContent?.includes(TALK_WORDS.reading)).toBe(false);
    await frames();
    await expect.poll(box).not.toBeNull();
    type(box() as HTMLTextAreaElement, 'Keep the old table');
    await expect.poll(() => box()?.value).toBe('Keep the old table');
    await expect.poll(() => (pane()?.scrollHeight ?? 0) - (pane()?.clientHeight ?? 0)).toBeGreaterThan(600);
    (pane() as HTMLElement).scrollTop = 600;
    await expect.poll(scrolled).toBe(600);
    await frames();

    let reloads = 0;
    const served: Served = {
      running: '/assets/index-old.js',
      read: () => Promise.resolve(page('/assets/index-new.js')),
      // The browser's reload: the page is left, and drawn anew in a document that holds only what the browser kept.
      reload: () => {
        reloads += 1;
        window.dispatchEvent(new Event('pagehide'));
        // The window's place is in the history record as the page is left.
        expect(kept()).toBe(600);
        root.unmount();
        container.replaceChildren();
        root = createRoot(container);
        show();
      },
    };
    expect(await reloadIfServedAnew(served)).toBe(true);
    expect(reloads).toBe(1);
    await expect.poll(() => box()?.value).toBe('Keep the old table');
    await expect.poll(scrolled).toBe(600);
    // Checked again, a page that still runs the old entry is not read again for the same one.
    expect(await reloadIfServedAnew(served)).toBe(false);
    expect(reloads).toBe(1);
  });
});
