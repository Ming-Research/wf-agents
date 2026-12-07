// How often the System view reads its span again as changes come: at most once in `SPAN_EVERY_MS`, and at once where a
// reason other than a change asks for it (decision the-system-view-reads-its-span-at-most-once-a-minute).

import { useEffect, useMemo, useRef } from 'react';

/// The least time between two reads of the span that changes ask for. A read of it took the engine 132 ms on average,
/// and the view made up to 51 in one minute while works changed (research/system-read-measured.md).
export const SPAN_EVERY_MS = 60_000;

/// A read asked for as changes come, run at most once in `every` milliseconds: at once where the last ran that long ago,
/// else once, that long after the last. While what it reads for is hidden it runs nothing, and runs once it is shown
/// where something was asked meanwhile.
export class Paced {
  private readonly read: () => void;
  private readonly every: number;
  private readonly now: () => number;
  private last: number;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private shown = true;
  private missed = false;

  /// `read` was run just now, as a view reads what it shows as it is drawn.
  constructor(read: () => void, every: number, now: () => number = Date.now) {
    this.read = read;
    this.every = every;
    this.now = now;
    this.last = now();
  }

  /// Something changed that the read would show.
  ask() {
    if (!this.shown) {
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

  /// Reads at once, whatever was asked before: as the view is shown again, the stream of changes opens again or a
  /// week begins.
  runNow() {
    this.cancel();
    this.missed = false;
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

  private run() {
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
