// A cell's words as the item's window holds them where the card names them, read a page at a time as the item's talk
// is (`talk.ts`): the words of a cell of a work that never ends grow for as long as it runs, so the window holds their
// latest page as it opens the item, the messages written while it stays open, and the pages before that the owner
// asked for, or that `m` needed to reach a reply the owner has not read; at most `TALK_MOST` messages, or as many as the
// owner's own reads made it hold. The messages are versions of the words' block, numbered among all its versions, a
// version that is no message leaving a gap. Pure, so that the rules of what is read and what is kept are tested without
// drawing.

import { TALK_MOST, TALK_PAGE, type WordsAsked, type WordsPart, type WordsVersion } from '../works-api';
import type { TalkRead } from './talk';

/// A cell's words as the window holds them: the work and the block; its messages read, in the order written, with no
/// message left out between the oldest held and the newest; the number of the newest version the reads reached, a
/// message or not, after which the next read begins; how many messages the words hold and how many come before the
/// oldest held, as the read that knew most said; and the most it holds as messages come: `TALK_MOST`, or as many as the
/// owner's own reads of the pages before made it hold.
export interface WordsHeld {
  work: number;
  block: string;
  versions: WordsVersion[];
  upto: number;
  messages: number;
  earlier: number;
  most: number;
}

/// What the window reads of the words when the block has `count` versions: the latest page among them, where nothing of
/// this block is held; else the messages among the versions written after the newest the reads reached, up to `count`,
/// so that they join what is held with no gap and what is in view stays where it is (principle
/// owner-keeps-their-place); past the most a page holds, the latest page again, in place of what is held. None where
/// nothing was written since.
export function nextWordsRead(
  held: WordsHeld | null,
  work: number,
  block: string,
  count: number,
): { asked: WordsAsked; how: TalkRead } | null {
  const latest = { asked: { before: count + 1, count: TALK_PAGE }, how: 'latest' as const };
  if (held === null || held.work !== work || held.block !== block) return latest;
  const since = count - held.upto;
  if (since <= 0) return null;
  // As many messages as versions were written since: the messages among them are no more.
  return since <= TALK_MOST ? { asked: { before: count + 1, count: since }, how: 'after' } : latest;
}

/// What the window holds once a page of the words read so is taken. The latest page replaces what was held, and the
/// most it holds goes back to `TALK_MOST`. The messages written after the newest version the reads reached are added
/// after those held, and the oldest held go where that takes what is held past its most. A page before the oldest held, which the owner's own read
/// asks for, is added before it where it was asked before the oldest held now, and what is held then is its most where
/// that is past `TALK_MOST`; else it is dropped: what was held was replaced while it was read.
export function tookWords(
  held: WordsHeld | null,
  work: number,
  block: string,
  page: WordsPart,
  how: TalkRead,
  asked: WordsAsked = {},
): WordsHeld {
  // The newest version the read reached: the one before the number it was asked below, else the newest it gave.
  // default: a read that gave no message and was asked below no number reached none.
  const upto = asked.before === undefined ? (page.versions.at(-1)?.version.number ?? 0) : asked.before - 1;
  const latest: WordsHeld = {
    work,
    block,
    versions: page.versions,
    upto,
    messages: page.messages,
    earlier: page.earlier,
    most: TALK_MOST,
  };
  if (held === null || held.work !== work || held.block !== block || how === 'latest') return latest;
  if (how === 'after') {
    const merged = [...held.versions, ...page.versions.filter((v) => v.version.number > held.upto)];
    const kept = merged.slice(-held.most);
    return {
      ...held,
      versions: kept,
      upto: Math.max(held.upto, upto),
      messages: page.messages,
      earlier: held.earlier + merged.length - kept.length,
    };
  }
  const oldest = held.versions[0]?.version.number;
  if (oldest === undefined || asked.before !== oldest) return held;
  const versions = [...page.versions, ...held.versions];
  return { ...held, versions, earlier: page.earlier, most: Math.max(held.most, versions.length) };
}

/// What the window reads so that `m` reaches a reply the owner has not read, by the number of its version, that is
/// older than the oldest message held: the page before the oldest held, of as many messages as versions lie between,
/// at most `TALK_MOST`, the rest read the same way once it is held. None where every such reply is held.
export function reachBackWords(held: WordsHeld | null, unread: number[]): { before: number; count: number } | null {
  const oldest = held?.versions[0]?.version.number;
  if (oldest === undefined) return null;
  const missing = unread.filter((n) => n < oldest);
  if (missing.length === 0) return null;
  return { before: oldest, count: Math.min(TALK_MOST, oldest - Math.min(...missing)) };
}
