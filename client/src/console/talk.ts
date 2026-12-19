// The conversation of all participants as the item's window holds it, read a page at a time: the talk of a
// project's root grows for as long as the project runs, so the window holds its latest page as it opens the item, the
// pages before it that the owner asked for, or that `m` needed to reach a message the owner has not read, and the
// messages said while it stays open; at most `TALK_MOST` messages, or as many as the owner's own reads made it hold, so
// that only the owner's presses make it hold more and the time it stays open does not. Pure, so that the rules of what
// is read and what is kept are tested without drawing.

import {
  type Recipient, TALK_MOST, TALK_PAGE, type TalkAnswered, type TalkAsked, type TalkMessage, type TalkPage,
} from '../works-api';

/// The conversation pages in work order. The most recent read supplies
/// the recipients and answer coverage for all the pages the owner holds.
export interface TalkHeld {
  item: number;
  messages: TalkMessage[];
  latest: number;
  answered: TalkAnswered;
  most: number;
  seen?: number;
  root?: boolean;
  recipients?: Recipient[];
  total?: number;
  earlier?: number;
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
export function nextRead(held: TalkHeld | null, item: number, talked: number, seen?: number): { asked: TalkAsked; how: TalkRead } | null {
  const latest = { asked: { count: TALK_PAGE }, how: 'latest' as const };
  if (held === null || held.item !== item) return latest;
  if (held.atQuestion) return null;
  if (held.seen !== undefined) {
    // New messages and answers to earlier requests may arrive independently.
    if (held.latest >= talked && (seen === undefined || held.seen >= seen)) return null;
    const added = Math.max(0, talked - held.latest);
    return added > TALK_MOST ? latest : { asked: { count: Math.max(TALK_PAGE, added) }, how: 'after' };
  }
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
    root: page.root,
    recipients: page.recipients,
    seen: page.seen,
    total: page.total,
    earlier: page.earlier,
    atQuestion: how === 'question' && page.messages.at(-1)?.n !== page.latest,
  };
  if (held === null || held.item !== page.item || how === 'latest' || how === 'question') return latest;
  if (page.seen !== undefined && page.total !== undefined && held.seen !== undefined) {
    const current = page.seen >= held.seen ? latest : held;
    if (how === 'before') {
      if (page.before !== cursor(held.messages[0])) return held;
      const messages = [...page.messages, ...held.messages];
      // A page read above one opened at a question leaves it the page the owner reads.
      return {
        ...current,
        messages,
        earlier: page.earlier,
        most: Math.max(held.most, messages.length),
        atQuestion: held.atQuestion,
      };
    }
    if (page.seen < held.seen) return held;
    // default: a page read before totals were given counts its messages by the latest number.
    const size = page.total - (held.total ?? held.latest);
    if (size > page.messages.length || size < 0) return latest;
    const kept = held.messages.slice(0, Math.max(0, held.messages.length + size - page.messages.length));
    const messages = [...kept, ...page.messages].slice(-held.most);
    return { ...latest, messages, most: held.most, earlier: page.total - messages.length };
  }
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
  const oldest = cursor(held?.messages[0]);
  if (oldest !== undefined && held?.earlier !== undefined) {
    const missing = unread.some((n) => !held.messages.some((m) => identity(m) === n));
    return missing && held.earlier > 0 ? { before: oldest, count: Math.min(TALK_MOST, held.earlier) } : null;
  }
  if (oldest === undefined) return null;
  const missing = unread.filter((n) => n < oldest);
  if (missing.length === 0) return null;
  return { before: oldest, count: Math.min(TALK_MOST, oldest - Math.min(...missing)) };
}

/// Old cell messages keep their work place. Negative keys are local to the window only.
export const identity = (m: TalkMessage): number => m.words === undefined ? m.n : -Number(m.place);
// default: a message with no place is a talk message, whose number orders it as a place does.
export const cursor = (m: TalkMessage | undefined) => m?.place ?? m?.n;

// default: only an old two-party message leaves its recipient out, and its recipient was the other side.
export const recipient = (m: Pick<TalkMessage, 'to' | 'from'>) => m.to ?? (m.from === 'owner' ? 'architect' : 'owner');

export function answeredNow(m: TalkMessage, answered: TalkAnswered): TalkMessage {
  if (m.question !== undefined) return m;
  if (m.from !== 'owner') return m;
  const carried = m.words?.carried;
  if (m.words !== undefined && !carried) return m;
  // default: a role or queue with no answer covers zero messages.
  const through = carried ? answered.ownerMessages?.[carried[0]] ?? 0
    // default: as above; an old page's `owner` coverage was the architect's alone.
    : answered.byRole?.[recipient(m)] ?? (recipient(m) === 'architect' ? answered.owner ?? 0 : 0);
  const covered = (carried ? carried[1] : m.n) <= through;
  return m.answered === covered ? m : { ...m, answered: covered };
}

/// The page of the talk the engine gives for what is asked, out of the whole talk: the latest messages numbered below
/// `before`, at most `count` of them, `TALK_PAGE` where none is given. Made-up data and the tests answer by it as the
/// engine does.
export function talkPageOf(whole: TalkPage, asked: TalkAsked = {}): TalkPage {
  // default: a message with no place is a talk message, ordered by its number.
  const below = whole.messages.filter((m) => asked.before === undefined || (m.place ?? m.n) < asked.before);
  // default: a page with no count asked for holds the page's number of messages.
  const count = asked.count ?? TALK_PAGE;
  const messages = count === 0 ? [] : below.slice(-count);
  if (whole.seen === undefined) return { ...whole, messages };
  return { ...whole, messages, before: asked.before, earlier: below.length - messages.length };
}

/// A whole talk of these messages, as the engine says how it stands: its latest number and how far each side's messages
/// are answered, the furthest each side had read.
export function talkOf(
  item: number,
  title: string,
  project: string | null,
  messages: Omit<TalkMessage, 'answered'>[],
): TalkPage {
  const read = (side: string, to: string) => Math.max(0, ...messages.filter((m) => m.from === side && recipient(m) === to).map((m) => m.after));
  const roles = [...new Set(messages.filter((m) => m.from !== 'owner').map((m) => m.from))];
  const byRole = Object.fromEntries(roles.map((role) => [role, read(role, 'owner')]));
  return {
    item,
    title,
    project,
    // default: a talk with no message has its latest at none, 0.
    latest: messages.at(-1)?.n ?? 0,
    answered: {
      owner: read('architect', 'owner'), architect: read('owner', 'architect'),
      ...(messages.some((m) => m.to !== undefined) ? { byRole } : {}),
    },
    messages: messages.map((m) => ({ ...m, answered: m.n <= read(recipient(m), m.from) })),
  };
}
