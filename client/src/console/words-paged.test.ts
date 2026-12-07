// What the item's window reads of a cell's words and what it holds (`words-paged.ts`), on pages as the engine gives
// them (`pages.ts`): the latest page as it opens the item; what was written after the newest version read, added after
// it, so that what is in view stays; no read where nothing was written, though the last version is no message; never a
// gap; the page before the oldest held where the owner asks for it or `m` needs it, dropped where what is held was
// replaced; and at most `TALK_MOST` held as messages come, or as many as the owner's own reads made it hold.

import { describe, expect, it } from 'vitest';

import { TALK_MOST, TALK_PAGE, type Version } from '../works-api';
import { versionsPartOf, wordsPartOf } from '../works/pages';
import { nextWordsRead, reachBackWords, tookWords, type WordsHeld } from './words-paged';

/// The versions of a cell's words, `count` of them: of each three, the owner's words, the cell's reply, and a version of
/// the cell's that holds nothing, which is no message.
const versions = (count: number): Version[] =>
  Array.from({ length: count }, (_, i) => {
    const number = i + 1;
    const kind = number % 3;
    return {
      at: 100 + number,
      number,
      time: 1_000 * number,
      by: kind === 1 ? { kind: 'owner' } : { kind: 'run', run: number, cell: 'write' },
      meaning: number,
      value: null,
      saidTo: null,
      chars: kind === 0 ? 0 : 10,
      empty: kind === 0,
      reply: kind === 2,
    } as Version;
  });

/// The page of the words of `count` versions asked so.
const page = (count: number, asked: { before?: number; count?: number } = {}) =>
  wordsPartOf(versions(count), (n) => `words ${n}`, asked);
const numbers = (held: WordsHeld) => held.versions.map((v) => v.version.number);
/// The numbers of the messages among the versions from `from` to `to`.
const messagesIn = (from: number, to: number) =>
  Array.from({ length: to - from + 1 }, (_, i) => from + i).filter((n) => n % 3 !== 0);

/// The words held once the latest page of `count` versions is read as the window opens the item.
const opened = (count: number): WordsHeld => {
  const next = nextWordsRead(null, 7, 'write_words', count);
  if (next === null) throw new Error('nothing held reads the latest page');
  return tookWords(null, 7, 'write_words', page(count, next.asked), next.how, next.asked);
};

describe('the pages of what grows with a work, as the engine gives them', () => {
  it("gives a block's versions that hold something ten at a time, the latest first, with how many come before", () => {
    const part = versionsPartOf(versions(60));
    expect(part.versions.map((v) => v.number)).toEqual(messagesIn(46, 59));
    expect(part.earlier).toBe(30);
    expect(versionsPartOf(versions(60), 2)).toEqual({ versions: [versions(60)[0]], earlier: 0 });
  });

  it("gives a cell's messages, the owner's words and the cell's replies, the latest first, with how many come before", () => {
    const part = page(30);
    expect(part.versions.map((v) => v.version.number)).toEqual(messagesIn(18, 29));
    expect([part.messages, part.earlier]).toEqual([20, 12]);
    expect(part.versions.map((v) => v.content)).toEqual(messagesIn(18, 29).map((n) => `words ${n}`));
    expect(page(30, { before: 5, count: 100 }).versions.map((v) => v.version.number)).toEqual([1, 2, 4]);
  });
});

describe("the window's reads of a cell's words", () => {
  it('reads the latest page among the versions the page knows where nothing of the block is held', () => {
    expect(nextWordsRead(null, 7, 'write_words', 30)).toEqual({ asked: { before: 31, count: TALK_PAGE }, how: 'latest' });
    expect(nextWordsRead(opened(30), 8, 'write_words', 30)?.how).toBe('latest');
    expect(nextWordsRead(opened(30), 7, 'p1_words', 30)?.how).toBe('latest');
    expect(numbers(opened(30))).toEqual(messagesIn(18, 29));
  });

  // The last version of the words is no message: a read of the page that finds the block as it was reads nothing. Fails
  // where each read of the work's page reads the words again for a version that is no message.
  it('reads what was written after the newest version read, nothing where nothing was, and the latest page past what one read holds', () => {
    const held = opened(30);
    expect(nextWordsRead(held, 7, 'write_words', 30)).toBeNull();
    expect(nextWordsRead(held, 7, 'write_words', 34)).toEqual({ asked: { before: 35, count: 4 }, how: 'after' });
    expect(nextWordsRead(held, 7, 'write_words', 30 + TALK_MOST + 1)?.how).toBe('latest');
  });

  it('adds what was written after the newest version read after what is held, so that what is in view stays', () => {
    const held = opened(30);
    const next = nextWordsRead(held, 7, 'write_words', 34);
    if (next === null) throw new Error('four versions came');
    const added = tookWords(held, 7, 'write_words', page(34, next.asked), next.how, next.asked);
    expect(numbers(added)).toEqual(messagesIn(18, 34));
    expect([added.upto, added.messages, added.earlier]).toEqual([34, 23, 12]);
    expect(nextWordsRead(added, 7, 'write_words', 34)).toBeNull();
  });

  it('drops the oldest held past the most it holds, counting them among those before', () => {
    let held = opened(30);
    for (let count = 60; count <= 300; count += 30) {
      const next = nextWordsRead(held, 7, 'write_words', count);
      if (next === null) throw new Error('thirty versions came');
      held = tookWords(held, 7, 'write_words', page(count, next.asked), next.how, next.asked);
    }
    expect(held.versions).toHaveLength(TALK_MOST);
    expect(numbers(held).at(-1)).toBe(299);
    expect(held.earlier + held.versions.length).toBe(held.messages);
  });

  it('adds the page before the oldest held where it was asked before it, and drops it where what is held was replaced', () => {
    const held = opened(30);
    const asked = { before: 19, count: TALK_PAGE };
    const joined = tookWords(held, 7, 'write_words', page(30, asked), 'before', asked);
    expect(numbers(joined)).toEqual(messagesIn(7, 29));
    expect(joined.earlier).toBe(4);
    const replaced = tookWords(held, 7, 'write_words', page(30, { before: 7, count: TALK_PAGE }), 'before', {
      before: 7,
      count: TALK_PAGE,
    });
    expect(replaced).toBe(held);
  });

  it('holds as many as the owner read back to, past the most it holds as messages come', () => {
    let held = opened(300);
    for (let i = 0; i < 20; i += 1) {
      const oldest = held.versions[0].version.number;
      const asked = { before: oldest, count: TALK_PAGE };
      held = tookWords(held, 7, 'write_words', page(300, asked), 'before', asked);
    }
    expect(held.versions.length).toBeGreaterThan(TALK_MOST);
    expect(held.most).toBe(held.versions.length);
    // The latest page again gives the most back.
    const latest = tookWords(held, 7, 'write_words', page(300, { before: 301, count: TALK_PAGE }), 'latest', {
      before: 301,
      count: TALK_PAGE,
    });
    expect([latest.versions.length, latest.most]).toEqual([TALK_PAGE, TALK_MOST]);
  });

  it('reads back for `m` to a reply not read that is older than the oldest held, as many versions as lie between', () => {
    const held = opened(30);
    expect(reachBackWords(held, [20, 29])).toBeNull();
    expect(reachBackWords(held, [5, 29])).toEqual({ before: 19, count: 14 });
    expect(reachBackWords(null, [5])).toBeNull();
  });
});
