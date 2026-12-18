// The messages to the owner that the owner has not read, in a real browser (Chromium), where layout and the page's
// visibility are the browser's own: m and M walk the items by the messages not read in them and bring a message into
// view of the item's window; a message stays unread however long it stands in full view of the window, and a press on
// its mark is what reads it, told to the engine as a mark of that message of the item's conversation.

import '../styles/tokens.css';
import '../styles/parts.css';
import './console.css';

import { createRoot } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import type { Act } from '../works-api';
import { ConsolePage } from './index';
import { repliesSource } from './replies.fixtures';

describe('the messages to the owner that the owner has not read, in the console', () => {
  let container: HTMLDivElement;
  let unmount: () => void;
  let acts: [number, Act][];
  beforeEach(() => {
    localStorage.clear();
    window.location.hash = '';
    container = document.createElement('div');
    container.style.cssText = 'position: fixed; inset: 0; display: flex';
    document.body.append(container);
    delete (window as { consoleScene?: unknown }).consoleScene;
    const made = repliesSource();
    acts = made.acts;
    const root = createRoot(container);
    root.render(<ConsolePage source={made.source} />);
    unmount = () => root.unmount();
  });
  afterEach(() => {
    unmount();
    container.remove();
    localStorage.clear();
    window.location.hash = '';
  });

  const key = (k: string) =>
    document.body.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, cancelable: true }));
  const inAddress = () => Number(/#\/console\/items\/(\d+)/.exec(window.location.hash)?.[1] ?? Number.NaN);
  /// What scrolls the item's window on the console.
  const pane = () => container.querySelector<HTMLElement>('.cw-inner');
  /// The messages of the item's conversation to the owner, which the architect wrote.
  const replies = () => [...container.querySelectorAll<HTMLElement>('.cw-message[data-talk]:not(.cw-message-owner)')];
  const unread = () => replies().filter((r) => r.hasAttribute('data-unread'));
  /// How far the top of a reply is below the top of the window's pane.
  const below = (el: HTMLElement) => el.getBoundingClientRect().top - (pane()?.getBoundingClientRect().top ?? 0);
  const drawn = () =>
    expect.poll(() => (window as { consoleScene?: { stats: { items: number } } }).consoleScene?.stats.items ?? 0).toBeGreaterThan(0);
  const sleep = (ms: number) => new Promise<void>((done) => setTimeout(done, ms));
  /// Whether a reply is whole within the window's pane: the stand in view that once began the second a reply had to.
  const whole = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    const p = (pane() as HTMLElement).getBoundingClientRect();
    return r.top >= p.top - 1 && r.bottom <= p.bottom + 1;
  };
  /// Whether the end of a reply taller than the pane is within it: the other stand in view that once counted.
  const endInView = (el: HTMLElement) => {
    const r = el.getBoundingClientRect();
    const p = (pane() as HTMLElement).getBoundingClientRect();
    return r.bottom <= p.bottom + 1 && r.bottom > p.top + 1;
  };
  /// The window's size changes while a reply stands in view: a page that watches where its replies stand is made to look
  /// again, which nothing else does once the replies are drawn and the pane has stopped moving.
  const looked = () => window.dispatchEvent(new Event('resize'));
  /// How long a reply stands in view, once it does, with the page seen: twice the second a reply once had to. The page's
  /// timers run late in the browser: a read by a reply's being in view, a second's timer and the send after it, came 1.2
  /// seconds or more after the reply stood in view, so a wait just past the second would not find it.
  const LONG_IN_VIEW_MS = 2000;

  it('does not read a reply for its standing in view, however long, and reads each reply by a press on its mark, told as a mark of that reply', async () => {
    await drawn();
    // m goes to the first item with replies not read and brings its first into view.
    key('m');
    await expect.poll(inAddress).toBe(1);
    await expect.poll(() => replies().length).toBe(2);
    await expect.poll(() => unread().length).toBe(2);
    // The first reply is longer than the window, and brought to its top.
    await expect.poll(() => Math.abs(below(unread()[0]))).toBeLessThan(4);
    // m goes on to the second, which is short, and brings it into view; with the window then read on to its end, the end
    // of the first and the whole of the second stand in view together. The page being seen, both stay unread for as long
    // as they are in view, and nothing is told to the engine.
    key('m');
    await expect.poll(() => whole(unread()[1])).toBe(true);
    (pane() as HTMLElement).scrollTop = (pane() as HTMLElement).scrollHeight;
    await expect.poll(() => endInView(unread()[0]) && whole(unread()[1])).toBe(true);
    looked();
    await sleep(LONG_IN_VIEW_MS);
    expect(unread()).toHaveLength(2);
    expect(acts).toEqual([]);
    // A click on each reply reads it, and the engine is told each mark; r reads nothing.
    key('r');
    expect(acts).toEqual([]);
    const [first, second] = unread();
    first.click();
    await expect.poll(() => unread().length, { timeout: 10_000 }).toBe(1);
    second.click();
    await expect.poll(() => unread().length, { timeout: 10_000 }).toBe(0);
    expect(acts).toEqual([
      [expect.any(Number), { kind: 'mark', of: { kind: 'talk', n: 2 }, read: true }],
      [expect.any(Number), { kind: 'mark', of: { kind: 'talk', n: 3 }, read: true }],
    ]);
    // With nothing left in this item, m goes on to the next item that has a reply not read.
    key('m');
    await expect.poll(inAddress).toBe(7);
  });

  it('walks back with M from the last item with a reply not read, to the last reply of the item before, round from the first to the last', async () => {
    await drawn();
    // With nothing selected, M goes to the last item with replies not read, and its last.
    key('M');
    await expect.poll(inAddress).toBe(7);
    await expect.poll(() => replies().length).toBe(1);
    // Item 7 has no reply before it, so M goes to the item before, at its last reply, the short one, brought into view
    // from the top of the long one before it.
    key('M');
    await expect.poll(inAddress).toBe(1);
    await expect.poll(() => replies().length).toBe(2);
    await expect.poll(() => whole(replies()[1])).toBe(true);
  });

  it('takes a press of M made while the window still reads the item as a step after the one before it', async () => {
    // The console drawn again over items whose requests are read only when the test lets them, after their conversations.
    unmount();
    delete (window as { consoleScene?: unknown }).consoleScene;
    let release = (): void => undefined;
    const body = new Promise<void>((done) => (release = done));
    const root = createRoot(container);
    root.render(<ConsolePage source={repliesSource(body).source} />);
    unmount = () => root.unmount();
    await drawn();
    key('M');
    await expect.poll(inAddress).toBe(7);
    // The reply stands in the window, which cannot bring it into view until it has read the item's request.
    await expect.poll(() => replies().length).toBe(1);
    key('M');
    release();
    // The first press brings item 7's reply, and the second then goes on to the item before.
    await expect.poll(inAddress).toBe(1);
    await expect.poll(() => replies().length).toBe(2);
    await expect.poll(() => whole(replies()[1])).toBe(true);
  });
});
