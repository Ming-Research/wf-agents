// What the window beside the console shows of an item beyond what the interface gives: its body (a section for each
// datum its flow's card names, with the choices that wait for the owner where they stand in it), the messages under
// it, the owner's and the replies, where the questions put to the owner stand among them, and which sections start
// folded. Pure, so that the window draws made-up items as it will draw real ones.

import type { MessageOf, Question, Region, Remark, Summary, Writer } from '../works-api';
import { hasEnded, nowWords, SPEAKING_WORDS } from '../works/words';
import { pointersIn } from './markdown';

/// Who writes a message, or is named in one to receive it, besides a cell or a line of the flow.
export type Who = 'owner' | 'architect';

/// A cell of the engineer's flow a message can go to, or come from, by its id: the research (`R1`), the deep research
/// (`D1`), the implementation (`I1`), or a cell that asked the owner a question while working.
export type MessageCell = string;

/// A passage of the body, written in markdown.
export type Passage = { kind: 'text'; text: string };

/// A part of the body: a passage, or a choice that waits for the owner where it stands in the text, which the owner
/// may already have confirmed while others still wait. A choice a cell asked while working (`asks`) is answered to the
/// version of the work's question of that name; it holds the work (`holds`) where the engine's one list of what waits
/// on the owner names it, at the cell that asked it or at the merge.
export type Part =
  | Passage
  | {
      kind: 'choice';
      question: string;
      options: { label: string; detail: string }[];
      recommended: number | null;
      chosen: number | null;
      confirmed?: boolean;
      asks?: { cell: string; question: string; version: number };
      holds?: boolean;
      waitFor?: string;
      /// Why the cell that asked it does not run now, where its condition does not hold: the question holds the work at
      /// no cell.
      skipped?: string;
      /// The recorded remark on it.
      remark?: Remark;
      answer?: NonNullable<Question['answer']>;
    };

export type Choice = Extract<Part, { kind: 'choice' }>;

/// A message under the body: who wrote it, when, to whom, what of the body it quotes, and what it says. A cell writes
/// one, or is written to, by its id.
export type Message = {
  who: Who | MessageCell;
  /// The recorded writer of a person's message to a cell.
  author?: Writer;
  at: number;
  to: (Who | MessageCell)[];
  quote: string | null;
  text: string;
  /// Of the owner's words to a cell: whether a run of that cell was told them, as the engine says; of any other message, none.
  taken?: boolean;
  /// Of a reply of a cell that the engine counts as one: the block, the number of the version that holds it and the
  /// place of the entry that wrote it, by which the engine names it among what is new; of any other message, none.
  reply?: { block: string; version: number; at: number };
  /// Of a reply, the owner's words of the same block that it answers, by their version; none of any other message, and of
  /// a reply that answers none.
  repliesTo?: ReadVersion;
  /// The version of a cell's words that holds it, by which the window keys it, so that a page read above it moves no
  /// key; none of what the owner said from the window that no read holds yet, and of made-up messages.
  of?: ReadVersion;
};

/// A version of a block of the work, by its block and its number among the block's versions, as the engine names it.
export type ReadVersion = { block: string; version: number };

/// The messages with each reply standing under the owner's words it answers, after the replies already there; every other
/// message keeps its place. A reply whose words are not among the messages, as when they stand on a page not read yet,
/// stays where it was, and moves under them once they are.
export function inThreads(messages: readonly Message[]): Message[] {
  const key = (v: ReadVersion): string => `${v.block}/${v.version}`;
  const owners = new Map<string, number>();
  messages.forEach((m, i) => {
    if (m.who === 'owner' && m.of !== undefined) owners.set(key(m.of), i);
  });
  const under = new Map<number, Message[]>();
  const moved = new Set<number>();
  messages.forEach((m, i) => {
    const owner = m.reply !== undefined && m.repliesTo !== undefined ? owners.get(key(m.repliesTo)) : undefined;
    if (owner === undefined) return;
    moved.add(i);
    // default: words no reply was put under yet have none under them.
    under.set(owner, [...(under.get(owner) ?? []), m]);
  });
  // default: a message nothing was moved under has no replies after it.
  return messages.flatMap((m, i) => (moved.has(i) ? [] : [m, ...(under.get(i) ?? [])]));
}

/// What is said under the owner's latest words to a cell that it has not taken, `cell` being the cell they were said to
/// and `title` its title: a work that has ended runs no cell again; a round of that cell under way takes them as it goes
/// on; else the work's state says why the cell has not run on them.
export function heldWords(work: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>, cell: string, title: string): string {
  if (hasEnded(work)) return SPEAKING_WORDS.heldEnded(title);
  return work.now.kind === 'round' && work.now.cell === cell
    ? SPEAKING_WORDS.heldInRound(title)
    : SPEAKING_WORDS.held(title, nowWords(work));
}

/// For each cell, the place among the messages of the latest of the owner's words to it that it has not taken: the one
/// message that says why they wait. Words a cell took stand before the ones it did not, so no earlier message is left
/// without the note by any that a cell took.
export function latestNotTaken(messages: readonly Message[]): Map<string, number> {
  const last = new Map<string, number>();
  messages.forEach((m, i) => {
    if (m.who === 'owner' && m.taken === false) for (const cell of m.to) last.set(cell, i);
  });
  return last;
}

/// A section of the body: a datum the flow's card names, by its name, with the passages of its current version, and,
/// where the engine says a version of it is read, that version's text (`before`), which what is new
/// in it is found against.
export type BodySection = { title: string; parts: Part[]; before?: string };

/// The item's body and messages.
export type Body = {
  /// What the flow's card names, in its order.
  sections: BodySection[];
  messages: Message[];
};

/// Whether a section of the body, by its title, which is the datum the card names, is new to the owner, as the engine's
/// areas new in the item say.
export const sectionIsNew = (news: readonly Region[], title: string): boolean =>
  news.some((r) => r.kind === 'section' && r.block === title);

/// The areas new in the item that a window shows: those it held, and those the engine says are new that it did not hold
/// yet. An area the owner's look cleared stays among them until the window goes, as it was when first shown, so that
/// nothing lit changes under the owner's eyes (principle owner-keeps-their-place). Gives `held` itself where nothing
/// was added.
export function holdNews(held: readonly Region[], now: readonly Region[]): readonly Region[] {
  const same = (a: Region, b: Region): boolean =>
    (a.kind === 'section' && b.kind === 'section' && a.block === b.block) ||
    (a.kind === 'part' && b.kind === 'part' && a.part === b.part);
  const added = now.filter((r) => !held.some((h) => same(h, r)));
  return added.length === 0 ? held : [...held, ...added];
}

/// Whether a part the page shows of every work, by the word the card names it by (`did`), is new to the owner, as the
/// engine's areas new in the item say.
export const partIsNew = (news: readonly Region[], part: string): boolean =>
  news.some((r) => r.kind === 'part' && r.part === part);

/// Whether a reply of a cell is unread by the owner, as the engine's unread messages of the item say: by its block and
/// the place of the entry that wrote it.
export const replyIsUnread = (unread: readonly Region[], reply: { block: string; at: number }): boolean =>
  unread.some((r) => r.kind === 'reply' && r.block === reply.block && r.at === reply.at);

/// Whether a message of the architect in the item's talk, by its number there, is unread by the owner, as the engine's
/// unread messages of the item say.
export const talkIsUnread = (unread: readonly Region[], n: number): boolean =>
  unread.some((r) => r.kind === 'talk' && r.n === n);

/// Whether a region of the item's unread messages is the message an act names.
const isMessage = (r: Region, m: MessageOf): boolean =>
  m.kind === 'talk' ? r.kind === 'talk' && r.n === m.n : r.kind === 'reply' && r.block === m.block && r.at === m.at;

/// The unread messages of an item once one is turned read or unread: the message taken out of them, and put back at their
/// end where it is turned unread.
export function turned(unread: readonly Region[], message: MessageOf, region: Region, read: boolean): Region[] {
  const others = unread.filter((r) => !isMessage(r, message));
  return read ? others : [...others, region];
}

/// The unread messages of an item once the owner has spoken: those of the architect where the words are to the architect
/// (`architect`), and the replies of each cell the words are to (`cells`), which the engine reads as it takes the words.
export function afterWords(
  unread: readonly Region[],
  messages: readonly Message[],
  said: { architect: boolean; cells: readonly string[] },
): Region[] {
  return unread.filter((r) => {
    if (r.kind === 'talk') return !said.architect;
    if (r.kind !== 'reply') return true;
    const m = messages.find((x) => x.reply?.block === r.block && x.reply.at === r.at);
    // default: a reply with no message drawn is of no cell the words are to.
    return m === undefined || !said.cells.includes(m.who);
  });
}

/// Which sections of the Item tab start folded as the window opens an item, though the owner has not folded them: a
/// section of the card by its title, a part the page shows of every work by its word, the talk with the architect, and
/// the owner's words to the cells with their answers; and whether any section that holds nothing new starts folded
/// (`anyFolded`), which a section of the card that draws several data reads of all of them.
export type Shut = {
  section: (title: string) => boolean;
  part: (part: string) => boolean;
  talk: boolean;
  agents: boolean;
  anyFolded: boolean;
};

/// Where something in the item is new in its card or a message of it is unread, and nothing in it waits on the owner,
/// each section that holds nothing of that, so that it stands near the top; else none, so that no question to answer is
/// folded away.
export function shutAtFirst(news: readonly Region[], unread: readonly Region[], waiting: boolean): Shut {
  const folds = news.length + unread.length > 0 && !waiting;
  return {
    section: (title) => folds && !sectionIsNew(news, title),
    part: (part) => folds && !partIsNew(news, part),
    talk: folds && !unread.some((r) => r.kind === 'talk'),
    agents: folds && !unread.some((r) => r.kind === 'reply'),
    anyFolded: folds,
  };
}

/// A question as a message quotes it to discuss it: its sentence, then each option's label, each on a line.
export const quoteOf = (c: Choice): string => [c.question, ...c.options.map((o) => o.label)].join('\n');

/// The messages about a question: those that quote its sentence.
export const messagesAbout = (messages: Message[], c: Choice): number[] =>
  messages.flatMap((n, i) => (n.quote !== null && n.quote.includes(c.question) ? [i] : []));

/// A text of the window that may hold a question it points to: by a key of where it stands, and what it says.
export type Pointing = { key: string; text: string };

/// Where each question that a text points to is drawn: where it was drawn before (`was`), while that text is still
/// drawn and still points to it, so that a page of messages read above it, or a text that comes to point to it, does
/// not move it (principle owner-keeps-their-place); else at the first pointer to it, the texts read in the order given.
/// By the question's name, the key of the text that holds it. A pointer to none of `names` holds nothing.
export function heldAt(
  texts: Pointing[],
  names: ReadonlySet<string>,
  was: ReadonlyMap<string, string> = new Map(),
): Map<string, string> {
  const at = new Map<string, string>();
  for (const [name, key] of was) {
    const still = texts.find((t) => t.key === key);
    if (names.has(name) && still !== undefined && pointersIn(still.text).includes(name)) at.set(name, key);
  }
  for (const t of texts) {
    for (const name of pointersIn(t.text)) if (names.has(name) && !at.has(name)) at.set(name, t.key);
  }
  return at;
}
