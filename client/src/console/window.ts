// What the window beside the console shows of an item beyond what the interface gives: its body (a section for each
// datum its flow's card names, with the choices that wait for the owner where they stand in it), which of its messages
// are unread, and which sections start folded. Pure, so that the window draws made-up items as it will draw real ones.

import type { MessageOf, Question, Region, Remark } from '../works-api';
import { pointersIn } from './markdown';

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
      reservation?: Remark;
      /// What the architect's remark says it awaits, as the engine gives it.
      awaits?: string;
      answer?: NonNullable<Question['answer']>;
      /// Why it was withdrawn, after which it can no longer be answered; none while it stands.
      withdrawn?: string;
    };

export type Choice = Extract<Part, { kind: 'choice' }>;

/// A section of the body: a datum the flow's card names, by its name, with the passages of its current version, and,
/// where the engine says a version of it is read, that version's text (`before`), which what is new
/// in it is found against.
export type BodySection = { title: string; parts: Part[]; before?: string };

/// The item's body.
export type Body = {
  /// What the flow's card names, in its order.
  sections: BodySection[];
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

/// Which sections of the Item tab start folded as the window opens an item, though the owner has not folded them: a
/// section of the card by its title, a part the page shows of every work by its word, and the item's conversation; and
/// whether any section that holds nothing new starts folded (`anyFolded`), which a section of the card that draws
/// several data reads of all of them.
export type Shut = {
  section: (title: string) => boolean;
  part: (part: string) => boolean;
  talk: boolean;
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
    talk: folds && !unread.some((r) => r.kind === 'talk' || r.kind === 'reply'),
    anyFolded: folds,
  };
}

/// A question as a message quotes it to discuss it: its sentence, then each option's label, each on a line.
export const quoteOf = (c: Choice): string => [c.question, ...c.options.map((o) => o.label)].join('\n');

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
