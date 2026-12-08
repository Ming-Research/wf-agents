import { afterEach, describe, expect, it, vi } from 'vitest';

import { type Heard, REOPEN_MS, type Stream, listen, listenShared } from './changes';

/// A stand-in for the browser's `EventSource`: the test opens it, sends on it, cuts it or gives it up.
class Fake implements Stream {
  readyState = 0;
  closed = false;
  onopen: ((e: Event) => void) | null = null;
  onerror: ((e: Event) => void) | null = null;
  onmessage: ((e: MessageEvent<string>) => void) | null = null;
  close() {
    this.closed = true;
    this.readyState = 2;
  }
  open() {
    this.readyState = 1;
    this.onopen?.(new Event('open'));
  }
  send(data: string) {
    this.onmessage?.(new MessageEvent('message', { data }));
  }
  /// Cut: the browser tries again by itself (CONNECTING), or gives up (CLOSED).
  cut(givenUp: boolean) {
    this.readyState = givenUp ? 2 : 0;
    this.onerror?.(new Event('error'));
  }
}

afterEach(() => vi.useRealTimers());

function opened() {
  const streams: Fake[] = [];
  const heard: Heard[] = [];
  const open: boolean[] = [];
  const stop = listen(
    (h) => heard.push(h),
    '/api/v1/changes',
    () => {
      const s = new Fake();
      streams.push(s);
      return s;
    },
    (o) => open.push(o),
  );
  return { streams, heard, open, stop };
}

describe('the stream of changes', () => {
  it('tells what happened, and that anything may have each time the stream opens again after a cut', () => {
    const { streams, heard } = opened();
    streams[0].open();
    expect(heard).toEqual([]);
    streams[0].send(JSON.stringify({ works: [3], items: false, copies: false, accounts: false, observations: false }));
    expect(heard).toEqual([{ works: [3], items: false, copies: false, accounts: false, observations: false }]);
    // The browser opens it again by itself, and what happened meanwhile was not heard.
    streams[0].cut(false);
    streams[0].open();
    expect(heard).toEqual([{ works: [3], items: false, copies: false, accounts: false, observations: false }, 'everything']);
    expect(streams).toHaveLength(1);
  });

  // What the engine says of the calls of the rounds under way is `going`, which no change of a work's records says: it is
  // heard as the engine says it, and left out of what does not say it.
  it('tells that what the rounds under way have come to changed where the engine says so, and says nothing of it else', () => {
    const { streams, heard } = opened();
    streams[0].open();
    streams[0].send(
      JSON.stringify({ works: [], items: false, copies: false, accounts: false, observations: false, going: true }),
    );
    streams[0].send(
      JSON.stringify({ works: [], items: false, copies: false, accounts: false, observations: false, going: false }),
    );
    expect(heard).toEqual([
      { works: [], items: false, copies: false, accounts: false, observations: false, going: true },
      { works: [], items: false, copies: false, accounts: false, observations: false },
    ]);
  });

  it('opens the stream again itself once the browser gave up on it, and reads everything then', () => {
    vi.useFakeTimers();
    const { streams, heard } = opened();
    streams[0].open();
    streams[0].cut(true);
    expect(streams).toHaveLength(1);
    vi.advanceTimersByTime(REOPEN_MS - 1);
    expect(streams).toHaveLength(1);
    vi.advanceTimersByTime(1);
    expect(streams).toHaveLength(2);
    streams[1].open();
    expect(heard).toEqual(['everything']);
    // Given up on again, it is opened again again.
    streams[1].cut(true);
    vi.advanceTimersByTime(REOPEN_MS);
    expect(streams).toHaveLength(3);
  });

  it('says the stream is lost while it is cut or given up on, and open again once it opens', () => {
    vi.useFakeTimers();
    const { streams, open } = opened();
    streams[0].open();
    streams[0].cut(false);
    streams[0].open();
    streams[0].cut(true);
    vi.advanceTimersByTime(REOPEN_MS);
    streams[1].open();
    expect(open).toEqual([true, false, true, false, true]);
  });

  it('reads as changed what an event does not say of, and no work where it names none', () => {
    const { streams, heard } = opened();
    streams[0].open();
    streams[0].send(JSON.stringify({ works: [3] }));
    streams[0].send(JSON.stringify({}));
    expect(heard).toEqual([
      { works: [3], items: true, copies: true, accounts: true, observations: true },
      { works: [], items: true, copies: true, accounts: true, observations: true },
    ]);
  });

  // The System view reads the span at once where the engine read a nightly workflow or a main's state changed: the
  // stream passes both on. Fails where the page never hears them.
  it('tells that a nightly workflow was read or a main changed where the engine says so', () => {
    const { streams, heard } = opened();
    streams[0].open();
    const quiet = { works: [], items: false, copies: false, accounts: false, observations: false };
    streams[0].send(JSON.stringify({ ...quiet, nightly: true, main: true }));
    expect(heard).toEqual([{ ...quiet, nightly: true, main: true }]);
  });

  it('reads everything on an event it cannot read', () => {
    const { streams, heard } = opened();
    streams[0].open();
    streams[0].send('not json');
    expect(heard).toEqual(['everything']);
  });

  it('closes the stream when stopped, and opens no other', () => {
    vi.useFakeTimers();
    const { streams, stop } = opened();
    streams[0].open();
    streams[0].cut(true);
    stop();
    vi.advanceTimersByTime(10 * REOPEN_MS);
    expect(streams).toHaveLength(1);
    const again = opened();
    again.stop();
    expect(again.streams[0].closed).toBe(true);
  });

  // An install starts the engine again, which cuts the stream: each time the page's one stream opens, the first time
  // too, the page checks that the engine serves the page it runs, each check its listeners name once, however many
  // name it. Fails where an opening is not checked, and so a page left open across an install reads answers its code
  // does not know, or where a listener's check is dropped or run twice.
  it('checks the page the engine serves each time the shared stream opens, the first time too, each check once', () => {
    const streams: Fake[] = [];
    vi.stubGlobal(
      'EventSource',
      class extends Fake {
        constructor() {
          super();
          streams.push(this);
        }
      },
    );
    const check = vi.fn(() => Promise.resolve(false));
    const other = vi.fn(() => Promise.resolve(false));
    const stops = [
      listenShared(() => undefined, check),
      listenShared(() => undefined, check),
      listenShared(() => undefined, other),
    ];
    try {
      expect(streams).toHaveLength(1);
      streams[0].open();
      expect([check.mock.calls.length, other.mock.calls.length]).toEqual([1, 1]);
      streams[0].cut(false);
      expect([check.mock.calls.length, other.mock.calls.length]).toEqual([1, 1]);
      streams[0].open();
      expect([check.mock.calls.length, other.mock.calls.length]).toEqual([2, 2]);
    } finally {
      stops.forEach((stop) => stop());
      vi.unstubAllGlobals();
    }
  });
});
