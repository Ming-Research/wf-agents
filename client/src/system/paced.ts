// How often the System view reads its span again as changes come: at most once in `SPAN_EVERY_MS`, and at once where
// what the Now part says may have changed. A read of the span took the engine 132 ms on average, and a minute held up
// to 51 reads of it (research/system-span-read-rate-measured.md): at most one read a minute takes at most one read's
// time a minute. What the span holds beyond the Now part is sums over weeks, which a minute late misleads no one about.

import { useEffect, useMemo, useRef } from 'react';

import { pageSeen } from '../seen';

/// The least time between two reads of the span that changes ask for.
export const SPAN_EVERY_MS = 60_000;

/// A read asked for as changes come, run at most once in `every` milliseconds: at once where the last ran that long
/// ago, else once, that long after the last. While what it reads for is hidden, or the page is (`seen`), it runs
/// nothing, and runs once it is shown where something was asked meanwhile.
export class Paced {
  private readonly read: () => void;
  private readonly every: number;
  private readonly now: () => number;
  private readonly seen: () => boolean;
  private last: number;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private shown = true;
  private missed = false;

  /// `read` was run just now, as a view reads what it shows as it is drawn.
  constructor(read: () => void, every: number, now: () => number = Date.now, seen: () => boolean = pageSeen) {
    this.read = read;
    this.every = every;
    this.now = now;
    this.seen = seen;
    this.last = now();
  }

  /// Something changed that the read would show.
  ask() {
    if (!this.shown || !this.seen()) {
      this.missed = true;
      return;
    }
    if (this.timer !== null) return;
    const wait = this.last + this.every - this.now();
    if (wait <= 0) {
      this.run();
      return;
    }
    this.timer = setTimeout(() => {
      this.timer = null;
      this.run();
    }, wait);
  }

  /// Reads at once, whatever was asked before: as the stream of changes opens again, what the Now part says may have
  /// changed, or a week begins. Hidden, it reads once it is shown.
  runNow() {
    this.cancel();
    this.run();
  }

  /// The view is shown, or hidden: hidden, a read waited for is kept for when it is shown again.
  show(shown: boolean) {
    this.shown = shown;
    if (!shown) {
      if (this.timer !== null) this.missed = true;
      this.cancel();
    } else if (this.missed) {
      this.runNow();
    }
  }

  /// Runs nothing more.
  stop() {
    this.cancel();
  }

  private cancel() {
    if (this.timer !== null) clearTimeout(this.timer);
    this.timer = null;
  }

  /// Reads where the view and the page are shown, else keeps the read for when they are.
  private run() {
    if (!this.shown || !this.seen()) {
      this.missed = true;
      return;
    }
    this.missed = false;
    this.last = this.now();
    this.read();
  }
}

/// A [`Paced`] read of `read`, while the view is `shown`; it reads the latest `read` given.
export function usePaced(read: () => void, every: number, shown: boolean): Paced {
  const latest = useRef(read);
  useEffect(() => {
    latest.current = read;
  });
  const paced = useMemo(() => new Paced(() => latest.current(), every), [every]);
  useEffect(() => paced.show(shown), [paced, shown]);
  useEffect(() => () => paced.stop(), [paced]);
  return paced;
}

/// Calls `run` each time `key` changes, as what it says of the engine changes: none while what it is made from is not
/// read yet, and the first read sets what a change is from.
export function useOnChange(key: string | null, run: () => void) {
  const was = useRef<string | null>(null);
  const latest = useRef(run);
  useEffect(() => {
    latest.current = run;
  });
  useEffect(() => {
    if (key === null || was.current === key) return;
    const first = was.current === null;
    was.current = key;
    if (!first) latest.current();
  }, [key]);
}
