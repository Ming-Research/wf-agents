// What the item's window reads of the talk with the architect and what it holds (`talk.ts`): the latest page as it
// opens the item; what was said after the newest held, added after it, so that what is in view stays; never a gap; the
// page before the oldest held where the owner asks for it or `m` needs it, dropped where what is held was replaced.

import { describe, expect, it } from 'vitest';

import { TALK_MOST, TALK_PAGE, type TalkMessage } from '../works-api';
import { canTake } from './fixtures';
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

  it('reads the latest page where nothing of the item is held', () => {
    const latest = { asked: { count: TALK_PAGE }, how: 'latest' };
    expect(nextRead(null, 7, 30)).toEqual(latest);
    expect(nextRead(took(null, talkPageOf(talk(30)), 'latest'), 8, 40)).toEqual(latest);
  });

  it('reads what was said after the newest held, up to the latest number, nothing where nothing was, and the latest page where more than one page holds was', () => {
    const held = took(null, talkPageOf(talk(30)), 'latest');
    expect(nextRead(held, 7, 30)).toBeNull();
    expect(nextRead(held, 7, 31)).toEqual({ asked: { before: 32, count: 1 }, how: 'after' });
    expect(nextRead(held, 7, 40)).toEqual({ asked: { before: 41, count: 10 }, how: 'after' });
    expect(nextRead(held, 7, 30 + TALK_MOST + 1)).toEqual({ asked: { count: TALK_PAGE }, how: 'latest' });
  });

  it('adds what was said after the newest held, so that what is in view stays, and takes the latest page where a gap would be left', () => {
    const held = took(null, talkPageOf(talk(30)), 'latest');
    const added = took(held, talkPageOf(talk(40), { before: 41, count: 10 }), 'after');
    expect([numbers(added), added.latest]).toEqual([range(23, 40), 40]);
    // What came does not begin right after the newest held: the latest page is taken.
    const gap = took(held, talkPageOf(talk(45), { count: 10 }), 'after');
    expect(numbers(gap)).toEqual(range(38, 45));
    // The latest page held is never more than a page.
    expect(numbers(took(null, talkPageOf(talk(30), { count: 20 }), 'latest'))).toEqual(range(23, 30));
  });

  it('holds at most the most a page holds while messages come, the oldest going from the top', () => {
    let held = took(null, talkPageOf(talk(8)), 'latest');
    for (let talked = 9; talked <= 158; talked++) {
      const next = nextRead(held, 7, talked);
      if (next === null) throw new Error(`nothing is read at ${talked}`);
      held = took(held, talkPageOf(talk(talked), next.asked), next.how);
      expect(held.messages.length).toBeLessThanOrEqual(TALK_MOST);
    }
    expect(numbers(held)).toEqual(range(59, 158));
  });

  it("holds as many as the owner's own reads of the pages before made it hold as messages come, and goes back to the most a page holds where the latest page replaces it", () => {
    const opened = took(null, talkPageOf(talk(200)), 'latest');
    const read = took(
      took(opened, talkPageOf(talk(200), { before: 193, count: TALK_MOST }), 'before'),
      talkPageOf(talk(200), { before: 93, count: 42 }),
      'before',
    );
    expect([numbers(read), read.most]).toEqual([range(51, 200), 150]);
    // A message comes: it is added at the bottom, and only one goes from the top, past the most the owner's reads made.
    const next = nextRead(read, 7, 201);
    if (next === null) throw new Error('nothing is read');
    const one = took(read, talkPageOf(talk(201), next.asked), next.how);
    expect([numbers(one), one.most]).toEqual([range(52, 201), 150]);
    // The latest page in place of what is held, as where more than a page holds came, holds the most a page holds again.
    const again = took(one, talkPageOf(talk(400)), 'latest');
    expect(again.most).toBe(TALK_MOST);
    // So does another item's talk.
    expect(took(read, { ...talkPageOf(talk(30)), item: 8 }, 'before').most).toBe(TALK_MOST);
  });

  it('adds a page before the oldest held where it ends right below it, and drops one read before what is held was replaced', () => {
    const held = took(null, talkPageOf(talk(30)), 'latest');
    const earlier = talkPageOf(talk(30), { before: 23 });
    expect(numbers(took(held, earlier, 'before'))).toEqual(range(15, 30));
    // While the page before 23 was read, more than a page holds was said and the latest page was taken in place of
    // what was held: the page read lands nowhere, rather than above a gap.
    const replaced = took(held, talkPageOf(talk(200)), 'latest');
    expect(took(replaced, earlier, 'before')).toBe(replaced);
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

it('keeps a forwarded owner request due until its own recipient answers the delivered prefix', () => {
  const first = { ...talk(1).messages[0], to: 'engineer', answered: false };
  const forwarded = { owner: 5, architect: 0, byRole: { architect: 5 } };
  expect(answeredNow(first, forwarded).answered).toBe(false);
  const answered = { ...forwarded, byRole: { engineer: 1 } };
  expect(answeredNow(first, answered).answered).toBe(true);
  expect(answeredNow({ ...first, n: 2 }, answered).answered).toBe(false);
});

it('holds old words by place and refreshes the answer to a carried owner message with no new message', () => {
  const old = {
    ...talk(1).messages[0], n: 0, place: 14, to: 'engineer',
    words: { block: 'i1_words', original: 'i1_words', cell: 'I1', version: 1, carried: ['engineer_owner_messages', 90] as [string, number] },
  };
  const page = {
    ...talk(1), seen: 91, total: 2, messages: [{ ...talk(1).messages[0], place: 81 }], earlier: 1,
    recipients: canTake('architect', 'engineer'), answered: { byRole: { architect: 1 }, ownerMessages: { engineer_owner_messages: 0 } },
  };
  const start = took(null, page, 'latest');
  const earlier = { ...page, before: 81, messages: [old], earlier: 0 };
  const held = took(start, earlier, 'before');
  expect(held.messages.map((m) => m.place)).toEqual([14, 81]);
  expect(answeredNow(old, held.answered).answered).toBe(false);
  const later = { ...page, seen: 99, answered: { ...page.answered, ownerMessages: { engineer_owner_messages: 90 } }, recipients: canTake('architect') };
  const refreshed = took(held, later, 'after');
  expect(refreshed.messages.map((m) => m.place)).toEqual([14, 81]);
  expect(answeredNow(old, refreshed.answered).answered).toBe(true);
  expect(took(refreshed, page, 'after').recipients).toEqual(canTake('architect'));
});
