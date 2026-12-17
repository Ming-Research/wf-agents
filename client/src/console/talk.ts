// The talk between the owner and the architect as the item's window holds it, read a page at a time: the talk of a
// project's root grows for as long as the project runs, so the window holds its latest page as it opens the item, the
// pages before it that the owner asked for, or that `m` needed to reach a message the owner has not read, and the
// messages said while it stays open; at most `TALK_MOST` messages, or as many as the owner's own reads made it hold, so
// that only the owner's presses make it hold more and the time it stays open does not. Pure, so that the rules of what
// is read and what is kept are tested without drawing.

import { TALK_MOST, TALK_PAGE, type TalkAnswered, type TalkAsked, type TalkMessage, type TalkPage } from '../works-api';

/// The talk of an item as the window holds it: the messages read, in the order they were said, numbered with no gap from
/// the oldest held to the newest; the number of the talk's latest message and how far each side's messages are
/// answered, as the read that knew of most messages said; and the most messages it holds as messages are said:
/// `TALK_MOST`, or as many as the owner's own reads of the pages before made it hold.
export interface TalkHeld {
  item: number;
  messages: TalkMessage[];
  latest: number;
  answered: TalkAnswered;
  most: number;
  /// The owner opened a question on an earlier page. New messages leave that page in view.
  atQuestion: boolean;
}

/// How a read of a page of the talk is taken: as the latest page, in place of what is held; as the messages said after
/// the newest held, added after them; as the page before the oldest held, added before it; or at a question.
export type TalkRead = 'latest' | 'after' | 'before' | 'question';

/// What the window reads of the talk when the number of its latest message is `talked`: the latest page, where nothing
/// of this item's talk is held; else the messages said after the newest held, up to `talked`, so that they join what is
/// held with no gap and what is in view stays where it is (principle owner-keeps-their-place); past the most a page
/// holds, the latest page again, in place of what is held. None where nothing was said since the newest held or the
/// owner is reading a question on an earlier page.
export function nextRead(held: TalkHeld | null, item: number, talked: number): { asked: TalkAsked; how: TalkRead } | null {
  const latest = { asked: { count: TALK_PAGE }, how: 'latest' as const };
  if (held === null || held.item !== item) return latest;
  if (held.atQuestion) return null;
  // default: a talk held with no message has its newest at none, 0.
  const newest = held.messages.at(-1)?.n ?? 0;
  const since = talked - newest;
  if (since <= 0) return null;
  return since <= TALK_MOST ? { asked: { before: talked + 1, count: since }, how: 'after' } : latest;
}

/// What the window holds once a page of the talk read so is taken. The latest page replaces what was held, and the
/// most it holds goes back to `TALK_MOST`. The messages said after the newest held are added after them, and the oldest
/// held go where that takes what is held past its most, so that it does not grow while the window stays open; where
/// they do not begin right after the newest held, the latest page replaces what was held, so that no gap is left. A
/// page before the oldest held, which the owner's own read asks for, is added before it where it ends right below it,
/// and what is held then is its most where that is past `TALK_MOST`; else the page is dropped: what was held was
/// replaced while it was read. Of the two reads, the one that knew of more messages says how the talk stands.
export function took(held: TalkHeld | null, page: TalkPage, how: TalkRead): TalkHeld {
  const latest: TalkHeld = {
    item: page.item,
    messages: page.messages.slice(-TALK_PAGE),
    latest: page.latest,
    answered: page.answered,
    most: TALK_MOST,
    atQuestion: how === 'question' && page.messages.at(-1)?.n !== page.latest,
  };
  if (held === null || held.item !== page.item || how === 'latest' || how === 'question') return latest;
  const standing = page.latest >= held.latest ? { latest: page.latest, answered: page.answered } : held;
  if (how === 'after') {
    // default: a talk held with no message has its newest at none, 0.
    const newest = held.messages.at(-1)?.n ?? 0;
    const added = page.messages.filter((m) => m.n > newest);
    if (added.length > 0 && added[0].n !== newest + 1) return latest;
    return { ...held, ...standingOf(standing), messages: [...held.messages, ...added].slice(-held.most) };
  }
  const oldest = held.messages[0]?.n;
  if (oldest === undefined) return held;
  const before = page.messages.filter((m) => m.n < oldest);
  if (before.at(-1)?.n !== oldest - 1) return held;
  const messages = [...before, ...held.messages];
  return { ...held, ...standingOf(standing), messages, most: Math.max(held.most, messages.length) };
}

const standingOf = ({ latest, answered }: { latest: number; answered: TalkAnswered }) => ({ latest, answered });

/// What the window reads so that `m` reaches a message of the architect the owner has not read that is older than the
/// oldest held: the page before the oldest held, of as many messages as reach the oldest such message, at most
/// `TALK_MOST`, the rest read the same way once it is held. None where every such message is held.
export function reachBack(held: TalkHeld | null, unread: number[]): { before: number; count: number } | null {
  const oldest = held?.messages[0]?.n;
  if (oldest === undefined) return null;
  const missing = unread.filter((n) => n < oldest);
  if (missing.length === 0) return null;
  return { before: oldest, count: Math.min(TALK_MOST, oldest - Math.min(...missing)) };
}

/// The message as the talk stands now: answered where the other side had read it at the furthest, which a page read
/// later says of a message read earlier.
export function answeredNow(m: TalkMessage, answered: TalkAnswered): TalkMessage {
  if (m.question !== undefined) return m;
  const upTo = m.from === 'owner' ? answered.owner : answered.architect;
  return m.answered === m.n <= upTo ? m : { ...m, answered: m.n <= upTo };
}

/// The page of the talk the engine gives for what is asked, out of the whole talk: the latest messages numbered below
/// `before`, at most `count` of them, `TALK_PAGE` where none is given. Made-up data and the tests answer by it as the
/// engine does.
export function talkPageOf(whole: TalkPage, asked: TalkAsked = {}): TalkPage {
  const below = whole.messages.filter((m) => asked.before === undefined || m.n < asked.before);
  // default: a page with no count asked for holds the page's number of messages.
  const count = asked.count ?? TALK_PAGE;
  return { ...whole, messages: count === 0 ? [] : below.slice(-count) };
}

/// A whole talk of these messages, as the engine says how it stands: its latest number and how far each side's messages
/// are answered, the furthest each side had read.
export function talkOf(
  item: number,
  title: string,
  project: string | null,
  messages: Omit<TalkMessage, 'answered'>[],
): TalkPage {
  const read = (side: TalkMessage['from']) => Math.max(0, ...messages.filter((m) => m.from === side).map((m) => m.after));
  return {
    item,
    title,
    project,
    // default: a talk with no message has its latest at none, 0.
    latest: messages.at(-1)?.n ?? 0,
    answered: { owner: read('architect'), architect: read('owner') },
    messages: messages.map((m) => ({ ...m, answered: m.n <= (m.from === 'owner' ? read('architect') : read('owner')) })),
  };
}
