// The talk between the owner and the architect as the item's window holds it, read a page at a time: the talk of a
// project's root grows for as long as the project runs, so the window holds its latest page, and the pages before it
// that the owner asked for, or that `m` needed to reach a message the owner has not read. Pure, so that the rules of
// what is read and what is kept are tested without drawing.

import { TALK_MOST, TALK_PAGE, type TalkAnswered, type TalkAsked, type TalkMessage, type TalkPage } from '../works-api';

/// The talk of an item as the window holds it: the messages read, in the order they were said, numbered with no gap from
/// the oldest held to the newest; the number of the talk's latest message and how far each side's messages are
/// answered, as the latest read said; and whether the owner holds pages before the latest page, which later reads then
/// add to rather than replace.
export interface TalkHeld {
  item: number;
  messages: TalkMessage[];
  latest: number;
  answered: TalkAnswered;
  earlier: boolean;
}

/// How a read of a page of the talk is taken: as the latest page, in place of what is held; as the messages said after
/// the newest held, added after them; or as the page before the oldest held, added before it.
export type TalkRead = 'latest' | 'after' | 'before';

/// What the window reads of the talk when the number of its latest message is `talked`: the latest page, where nothing
/// of this item's talk is held or the owner holds no page before the latest, so that what is held does not grow while
/// the window stays open; else the messages said after the newest held, where there are some and no more than one page
/// holds; past that, the latest page again, so that no gap is left between what is held and what was said. None where
/// the owner holds earlier pages and nothing was said since.
export function nextRead(held: TalkHeld | null, item: number, talked: number): { asked: TalkAsked; how: TalkRead } | null {
  const latest = { asked: { count: TALK_PAGE }, how: 'latest' as const };
  if (held === null || held.item !== item || !held.earlier) return latest;
  // default: a talk held with no message has its newest at none, 0.
  const newest = held.messages.at(-1)?.n ?? 0;
  const since = talked - newest;
  if (since <= 0) return null;
  return since <= TALK_MOST ? { asked: { count: since }, how: 'after' } : latest;
}

/// What the window holds once a page of the talk read so is taken. The latest page replaces what was held. The messages
/// said after the newest held are added after them, the latest read saying the talk's latest number and how far each
/// side is answered; where they do not reach the newest held, as when more was said between the window learning of it
/// and reading it, the latest page replaces what was held. A page before the oldest held is added before it, and the
/// owner then holds an earlier page.
export function took(held: TalkHeld | null, page: TalkPage, how: TalkRead): TalkHeld {
  const latest: TalkHeld = {
    item: page.item,
    messages: page.messages.slice(-TALK_PAGE),
    latest: page.latest,
    answered: page.answered,
    earlier: false,
  };
  if (held === null || held.item !== page.item || how === 'latest') return latest;
  // Of two reads, the one that knew of more messages says how the talk stands.
  const standing = page.latest >= held.latest ? { latest: page.latest, answered: page.answered } : held;
  if (how === 'after') {
    // default: a talk held with no message has its newest at none, 0.
    const newest = held.messages.at(-1)?.n ?? 0;
    const added = page.messages.filter((m) => m.n > newest);
    if (added.length > 0 && added[0].n !== newest + 1) return latest;
    return { ...held, ...standingOf(standing), messages: [...held.messages, ...added] };
  }
  // default: a talk held with no message has its oldest past every number.
  const oldest = held.messages[0]?.n ?? Infinity;
  const before = page.messages.filter((m) => m.n < oldest);
  return { ...held, ...standingOf(standing), messages: [...before, ...held.messages], earlier: true };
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
