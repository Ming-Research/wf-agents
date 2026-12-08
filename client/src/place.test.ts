// What the page keeps of where a window is scrolled, worked out from the history record's state and the window's
// height, in Node.

import { afterEach, describe, expect, it, vi } from 'vitest';

import { movedByContent, placeOf, reach, sameRecord, trailing, withPlace } from './place';

describe('the place of a window kept in a history record', () => {
  it('is read back as it was written, for what the window showed then', () => {
    expect(placeOf(withPlace(null, '1', 600), '1')).toBe(600);
  });

  it('is nothing for what the window shows now when the record kept the place of another', () => {
    expect(placeOf(withPlace(null, '1', 600), '7')).toBeNull();
  });

  it('is nothing in a record that holds none, or one whose state is not a place', () => {
    for (const state of [null, undefined, 'x', 3, {}, { window: null }, { window: { shows: '1' } }, { window: { shows: '1', top: 'a' } }]) {
      expect(placeOf(state, '1')).toBeNull();
    }
  });

  it('is nothing where the place is not a finite number, which a record may hold as it is cloned', () => {
    for (const top of [Number.NaN, Number.POSITIVE_INFINITY, Number.NEGATIVE_INFINITY]) {
      expect(placeOf({ window: { shows: '1', top } }, '1')).toBeNull();
    }
  });

  it('is written beside what else the record holds, which is kept', () => {
    expect(withPlace({ other: 1, window: { shows: '2', top: 5 } }, '1', 600)).toEqual({ other: 1, window: { shows: '1', top: 600 } });
  });
});

describe('where a window is brought to', () => {
  it('is the place, where the window can scroll that far', () => {
    expect(reach(600, 2000, 400)).toBe(600);
  });

  it('is the end of a window shorter than the place, and the top of one that cannot scroll', () => {
    expect(reach(5000, 2000, 400)).toBe(1600);
    expect(reach(600, 300, 400)).toBe(0);
  });
});

describe('a scroll that is the content\'s doing and not the owner\'s', () => {
  it('is one that leaves the window where it was, as one the browser made before the page looked', () => {
    expect(movedByContent(0, 0, 2000, 400)).toBe(true);
  });

  it('is one told after the content grew shorter than the place the window was at', () => {
    expect(movedByContent(600, 100, 500, 400)).toBe(true);
    expect(movedByContent(600, 0, 300, 400)).toBe(true);
  });

  it('is not one that moves a window to a place the content still reaches', () => {
    expect(movedByContent(0, 600, 2000, 400)).toBe(false);
    expect(movedByContent(600, 300, 2000, 400)).toBe(false);
    expect(movedByContent(1600, 1000, 2000, 400)).toBe(false);
  });
});

describe('the record a scroll may be written in', () => {
  it('is the one it was made in, and no other', () => {
    expect(sameRecord('#/console/items/1', '#/console/items/1')).toBe(true);
    expect(sameRecord('#/console/items/1', '#/works')).toBe(false);
  });
});

describe('a run that waits for the last ask', () => {
  afterEach(() => vi.useRealTimers());

  it('runs once, the wait after the last of asks that come within it', () => {
    vi.useFakeTimers();
    const run = vi.fn();
    const wait = trailing(run, 200);
    wait.again();
    vi.advanceTimersByTime(150);
    wait.again();
    vi.advanceTimersByTime(150);
    expect(run).not.toHaveBeenCalled();
    vi.advanceTimersByTime(50);
    expect(run).toHaveBeenCalledTimes(1);
    vi.advanceTimersByTime(1000);
    expect(run).toHaveBeenCalledTimes(1);
  });

  it('does not run once withdrawn', () => {
    vi.useFakeTimers();
    const run = vi.fn();
    const wait = trailing(run, 200);
    wait.again();
    wait.cancel();
    vi.advanceTimersByTime(1000);
    expect(run).not.toHaveBeenCalled();
  });
});
