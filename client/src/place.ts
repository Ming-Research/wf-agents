// Where a window of the page is scrolled, kept in the history record the owner is at, so that going back to the record,
// forward to it, or reading the page again at it, brings the window to where it was. A record the page makes (a new
// address, an item chosen in the tree) holds no place and opens its window at the top.

import { type RefObject, useEffect, useLayoutEffect, useRef } from 'react';

/// How long after the last scroll the place is written: the history takes only so many writes in a span (Safari's limit
/// is about a hundred in thirty seconds), and the place is of use only once the owner has stopped.
export const WRITE_AFTER_MS = 200;

/// The place a record holds: what the window showed, and how far it was scrolled.
type Place = { shows: string; top: number };

const isRecord = (v: unknown): v is Record<string, unknown> => typeof v === 'object' && v !== null;

/// How far the window was scrolled, as the record's `state` says, if it was showing `shows`; else nothing.
export function placeOf(state: unknown, shows: string): number | null {
  const place = isRecord(state) ? state.window : undefined;
  if (!isRecord(place) || place.shows !== shows) return null;
  return typeof place.top === 'number' && Number.isFinite(place.top) ? place.top : null;
}

/// The state of a record with the window's place set, what else it holds kept.
export function withPlace(state: unknown, shows: string, top: number): Record<string, unknown> {
  const place: Place = { shows, top };
  return { ...(isRecord(state) ? state : {}), window: place };
}

/// How far a window of this height can be scrolled to come nearest to `top`: a window shorter than the place it is
/// brought to is scrolled to its end.
export function reach(top: number, scrollHeight: number, clientHeight: number): number {
  return Math.max(0, Math.min(top, scrollHeight - clientHeight));
}

/// Whether a scroll made at the address `then` may be written at the address `now`: only the record it was made in
/// holds it, so that a write that comes after the owner moved on does not land on the record moved to.
export const sameRecord = (then: string, now: string): boolean => then === now;

/// A run that waits `ms` after the last time it is asked for: `again` asks for it, `cancel` withdraws a run waited for.
export function trailing(run: () => void, ms: number): { again: () => void; cancel: () => void } {
  let timer: ReturnType<typeof setTimeout> | null = null;
  const cancel = () => {
    if (timer !== null) clearTimeout(timer);
    timer = null;
  };
  return {
    cancel,
    again: () => {
      cancel();
      timer = setTimeout(() => {
        timer = null;
        run();
      }, ms);
    },
  };
}

/// Keeps the place of the window `scroller` in the history record while it shows `shows` and is `open`, and brings the
/// window back to the place the record holds on arriving at it: when what the window shows is drawn (`shows` is given
/// only then), when the window is shown again, and when the history goes to a record. The restore is a single scroll
/// and nothing stays running after it, so a window that grows later is not moved. With no `shows` nothing is written or
/// scrolled.
export function useKeptPlace(scroller: RefObject<HTMLElement | null>, shows: string | undefined, open: boolean) {
  // The scroll position this code gave the window, the scroll event of which is not the owner's.
  const given = useRef<number | null>(null);
  // The address of the record the owner last scrolled the window in, while a write of it is waited for.
  const dirty = useRef<string | null>(null);

  const restore = () => {
    const el = scroller.current;
    if (el === null || shows === undefined) return;
    const top = placeOf(window.history.state, shows);
    if (top === null) return;
    const to = reach(top, el.scrollHeight, el.clientHeight);
    if (to === el.scrollTop) return;
    given.current = to;
    el.scrollTop = to;
  };

  useLayoutEffect(() => {
    if (open) restore();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shows, open]);

  useEffect(() => {
    if (shows === undefined || !open) return;
    const on = () => restore();
    window.addEventListener('popstate', on);
    window.addEventListener('hashchange', on);
    return () => {
      window.removeEventListener('popstate', on);
      window.removeEventListener('hashchange', on);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shows, open]);

  useEffect(() => {
    const el = scroller.current;
    if (el === null || shows === undefined || !open) return;
    // A write that is waited for and has been made already finds nothing to write.
    const flush = () => {
      const then = dirty.current;
      dirty.current = null;
      if (then === null || !sameRecord(then, window.location.hash)) return;
      try {
        window.history.replaceState(withPlace(window.history.state, shows, el.scrollTop), '');
      } catch { // default: a browser that refuses the write loses this place only, and the window is as it was
        // The place of this record is not kept.
      }
    };
    const later = trailing(() => flush(), WRITE_AFTER_MS);
    const scrolled = () => {
      if (given.current === el.scrollTop) {
        given.current = null;
        return;
      }
      given.current = null;
      dirty.current = window.location.hash;
      later.again();
    };
    const leaving = () => {
      if (document.visibilityState === 'hidden') flush();
    };
    const pressed = (e: MouseEvent) => {
      if (e.target instanceof Element && e.target.closest('a') !== null) flush();
    };
    el.addEventListener('scroll', scrolled);
    el.addEventListener('click', pressed, true);
    window.addEventListener('pagehide', flush);
    document.addEventListener('visibilitychange', leaving);
    return () => {
      el.removeEventListener('scroll', scrolled);
      el.removeEventListener('click', pressed, true);
      window.removeEventListener('pagehide', flush);
      document.removeEventListener('visibilitychange', leaving);
      later.cancel();
      flush();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [shows, open]);
}
