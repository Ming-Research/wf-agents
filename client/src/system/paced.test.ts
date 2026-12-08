// The System view's span read again as changes come: at most once a minute, at once where the last read was a minute
// ago or more, else once a minute after it; at once where the view is shown again or the stream opens again; nothing
// while the view or the page is hidden, and once as both are shown where something changed meanwhile. Fails where
// each change reads the span, as every change of any work did, or where a change is left unread.

import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

import { Paced, SPAN_EVERY_MS } from './paced';

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

/// A paced read made just now, and how many times it has run since.
function paced() {
  const reads: number[] = [];
  const p = new Paced(() => reads.push(Date.now()), SPAN_EVERY_MS);
  return { p, reads };
}

describe('the span read again as changes come', () => {
  it('reads once more for ten changes in a minute, a minute after the read before, and at once a minute later', () => {
    const { p, reads } = paced();
    for (let i = 0; i < 10; i += 1) {
      vi.advanceTimersByTime(5_000);
      p.ask();
    }
    expect(reads).toHaveLength(0);
    vi.advanceTimersByTime(SPAN_EVERY_MS - 50_000 - 1);
    expect(reads).toHaveLength(0);
    vi.advanceTimersByTime(1);
    expect(reads).toHaveLength(1);
    // A change that comes a minute or more after the last read reads at once.
    vi.advanceTimersByTime(SPAN_EVERY_MS);
    p.ask();
    expect(reads).toHaveLength(2);
  });

  it('reads at once when asked to, dropping the read that waited', () => {
    const { p, reads } = paced();
    p.ask();
    p.runNow();
    expect(reads).toHaveLength(1);
    vi.advanceTimersByTime(SPAN_EVERY_MS);
    expect(reads).toHaveLength(1);
  });

  it('reads nothing while the view is hidden, and once as it is shown where something changed meanwhile', () => {
    const { p, reads } = paced();
    p.ask();
    p.show(false);
    vi.advanceTimersByTime(3 * SPAN_EVERY_MS);
    p.ask();
    expect(reads).toHaveLength(0);
    p.show(true);
    expect(reads).toHaveLength(1);
    // Shown again with nothing changed meanwhile, it reads nothing.
    p.show(false);
    p.show(true);
    expect(reads).toHaveLength(1);
  });

  it('reads nothing, even when asked to at once, while the page is hidden, and once as it is shown again', () => {
    let seen = true;
    const reads: number[] = [];
    const p = new Paced(() => reads.push(Date.now()), SPAN_EVERY_MS, Date.now, () => seen);
    p.ask();
    seen = false;
    vi.advanceTimersByTime(SPAN_EVERY_MS);
    p.runNow();
    expect(reads).toHaveLength(0);
    // Seen again, the page reads what it missed at once, as the view's read of everything does.
    seen = true;
    p.runNow();
    expect(reads).toHaveLength(1);
  });

  it('runs nothing once stopped', () => {
    const { p, reads } = paced();
    p.ask();
    p.stop();
    vi.advanceTimersByTime(2 * SPAN_EVERY_MS);
    expect(reads).toHaveLength(0);
  });
});
