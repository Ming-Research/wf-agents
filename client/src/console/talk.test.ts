// What the item's window reads of the talk with the architect and what it holds (`talk.ts`): the latest page, read again
// in place of what is held while the owner holds no earlier page; what came after the newest held, added after it, where
// the owner does; never a gap; the page before the oldest held where the owner asks for it or `m` needs it.

import { describe, expect, it } from 'vitest';

import { TALK_MOST, TALK_PAGE, type TalkMessage } from '../works-api';
import { answeredNow, nextRead, reachBack, type TalkHeld, talkOf, talkPageOf, took } from './talk';

/// A talk of this many messages, the owner's odd and the architect's even, each having read the one before it.
const said = (count: number): Omit<TalkMessage, 'answered'>[] =>
  Array.from({ length: count }, (_, i) => ({
    n: i + 1,
    at: 1_000 * (i + 1),
    from: i % 2 === 0 ? ('owner' as const) : ('architect' as const),
    after: i,
    text: `message ${i + 1}`,
  }));
const talk = (count: number) => talkOf(7, 'Greet', 'trial', said(count));
const numbers = (held: TalkHeld) => held.messages.map((m) => m.n);
const range = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);

describe("the window's reads of the talk", () => {
  it('gives a page as the engine does: the latest below the number asked for, at most as many as asked', () => {
    expect(talkPageOf(talk(30)).messages.map((m) => m.n)).toEqual(range(23, 30));
    expect(talkPageOf(talk(30), { before: 23, count: 8 }).messages.map((m) => m.n)).toEqual(range(15, 22));
    expect(talkPageOf(talk(30), { before: 3 }).messages.map((m) => m.n)).toEqual([1, 2]);
    expect(talkPageOf(talk(30), { count: 0 }).messages).toEqual([]);
    // How the talk stands is said whole on every page: its latest number, and how far each side is answered.
    expect([talkPageOf(talk(30), { count: 1 }).latest, talkPageOf(talk(30), { count: 1 }).answered]).toEqual([
      30,
      { owner: 29, architect: 28 },
    ]);
  });

  it('reads the latest page where nothing is held, where another item is, or where the owner holds no earlier page', () => {
    const latest = { asked: { count: TALK_PAGE }, how: 'latest' };
    expect(nextRead(null, 7, 30)).toEqual(latest);
    const held = took(null, talkPageOf(talk(30)), 'latest');
    expect(nextRead(held, 8, 40)).toEqual(latest);
    expect(nextRead(held, 7, 40)).toEqual(latest);
  });

  it('reads what came after the newest held where the owner holds an earlier page, nothing where nothing came, and the latest page where more than one page holds came', () => {
    const held = took(took(null, talkPageOf(talk(30)), 'latest'), talkPageOf(talk(30), { before: 23 }), 'before');
    expect([numbers(held), held.earlier]).toEqual([range(15, 30), true]);
    expect(nextRead(held, 7, 30)).toBeNull();
    expect(nextRead(held, 7, 40)).toEqual({ asked: { count: 10 }, how: 'after' });
    expect(nextRead(held, 7, 30 + TALK_MOST + 1)).toEqual({ asked: { count: TALK_PAGE }, how: 'latest' });
  });

  it('adds what came after the newest held with no gap, and takes the latest page where a gap would be left', () => {
    const held = took(took(null, talkPageOf(talk(30)), 'latest'), talkPageOf(talk(30), { before: 23 }), 'before');
    const added = took(held, talkPageOf(talk(40), { count: 10 }), 'after');
    expect([numbers(added), added.latest, added.earlier]).toEqual([range(15, 40), 40, true]);
    // More was said between the window learning of it and reading it: what came does not reach the newest held.
    const gap = took(held, talkPageOf(talk(45), { count: 10 }), 'after');
    expect([numbers(gap), gap.earlier]).toEqual([range(38, 45), false]);
    // The latest page held is never more than a page.
    expect(numbers(took(null, talkPageOf(talk(30), { count: 20 }), 'latest'))).toEqual(range(23, 30));
  });

  it('reads the page before the oldest held, of as many as reach the oldest message the owner has not read, at most the most a page holds', () => {
    const held = took(null, talkPageOf(talk(300)), 'latest');
    expect(reachBack(held, [296, 300])).toBeNull();
    expect(reachBack(held, [250, 298])).toEqual({ before: 293, count: 43 });
    expect(reachBack(held, [4])).toEqual({ before: 293, count: TALK_MOST });
    expect(reachBack(null, [4])).toBeNull();
  });

  it('marks a message read earlier answered as the latest read says', () => {
    const earlier = talkPageOf(talk(3)).messages[2];
    expect(earlier.answered).toBe(false);
    expect(answeredNow(earlier, { owner: 3, architect: 0 }).answered).toBe(true);
    expect(answeredNow(earlier, { owner: 2, architect: 9 }).answered).toBe(false);
  });
});
