// What the item's window draws of the card its work's flow names, in the card's order: each datum a section, a cell's
// questions and a cell's words each drawn as such, and each whether it stands now (`cardData`); each section the card
// names, with the data drawn in it (`cardEntries`); and each part the page shows of every work where the card puts it
// (what the work did, read a page at a time from the engine (`did.ts`), and the item's talk), so that the window names
// no flow and no cell (principle engine-knows-no-cell); and what it draws of the item's record of changes, from a page
// of the record (`RecordPart`). Pure, so that the window and its tests read the same.

import type { CardShown } from '../api';
import type { Actor, Question, RecordPart, Version, WorkPage } from '../works-api';
import { type ChangePiece, ADDED_PIECES, changedPieces, steppedPieces } from '../works/words';

/// The parts the page shows of every work, by the word the card names each by after `@`.
export const CARD_PARTS = ['did', 'talk'] as const;
export type CardPart = (typeof CARD_PARTS)[number];

/// What a name on the card begins with where it names a part, never a datum, as the flow's compiler reads it.
export const PART_MARK = '@';

/// An entry of the card: a datum of the flow, a part the page shows of every work, a section, which draws several data
/// under a title the flow writes, the later ones inside the first, or a name marked as a part that the page does not
/// know, which the window says it cannot draw rather than pass over (principle nothing-passes-for-normal).
export type CardEntry =
  | { kind: 'datum'; block: string }
  | { kind: 'part'; part: CardPart }
  | { kind: 'section'; title: string; data: string[]; folded: boolean }
  | { kind: 'unknown'; name: string };

const isPart = (word: string): word is CardPart => (CARD_PARTS as readonly string[]).includes(word);

/// The card's entries as the window draws them, in the card's order.
export function cardEntries(card: readonly CardShown[]): CardEntry[] {
  return card.map((entry): CardEntry => {
    if (typeof entry !== 'string') return { kind: 'section', ...entry };
    if (!entry.startsWith(PART_MARK)) return { kind: 'datum', block: entry };
    const word = entry.slice(PART_MARK.length);
    return isPart(word) ? { kind: 'part', part: word } : { kind: 'unknown', name: entry };
  });
}

/// The data the card names, in its order, those of its sections included.
export const dataOf = (card: readonly CardShown[]): string[] =>
  card.flatMap((entry) => (typeof entry !== 'string' ? entry.data : entry.startsWith(PART_MARK) ? [] : [entry]));

/// What a datum the card names is to the window, as the version of the flow the work runs on says it, never by the
/// datum's name (principle engine-knows-no-cell): a cell's questions (`questions`), where those of its questions that
/// wait for an answer stand; a cell's words (`words`), where the owner's words to the cell and its replies stand, with
/// the box to write to it; or a text (`text`), drawn as a section of its latest version, which is a cell's where runs
/// of that cell alone wrote every version of it that holds something. `section` is the title of the card's section it
/// stands in, and `inside` whether it is a later datum of that section, drawn inside its first.
///
/// Whether each stands now:
/// - a later text of a section stands while it is not taken up by the first: its latest version that holds something
///   was written after the first's latest, or the first has none, as a draft stands until the policy is written from
///   it; or while a question of its cell waits for an answer;
/// - any other text of a cell whose questions the card names stands only while one of its questions waits: the owner
///   reads it to answer, and once the owner has answered, nothing more waits on it;
/// - a cell's questions stand while one of them waits;
/// - a cell's words stand, where the card names the cell's questions, while a text of the cell stands, a question of
///   the cell waits, or a reply of the cell is unread, so that the blue number never counts one that stands nowhere;
///   and always otherwise;
/// - every other datum always stands.
export interface CardDatum {
  kind: 'questions' | 'words' | 'text';
  block: string;
  /// The cell it is of; none of a text no one cell alone wrote.
  cell: string | null;
  section: string | null;
  inside: boolean;
  stands: boolean;
}

/// Whether a question put to the owner waits for an answer: it is asked, not withdrawn, and its latest version has no
/// answer.
export const unanswered = (q: Question): boolean =>
  q.withdrawn === null && q.ask !== null && q.version !== null && q.answer === null;

/// The place of the latest version of a datum that holds something; none where none does.
const latestAt = (page: Pick<WorkPage, 'blocks'>, block: string): number | null =>
  // default: a datum none of whose versions holds anything has no latest place, which the callers read as none.
  versionsShown(page, block).at(-1)?.at ?? null;

/// A datum the card names, where the card puts it: the section it stands in and the first datum of that section, none
/// of a datum named by itself, and whether it is a later datum of its section.
type Placed = Pick<CardDatum, 'kind' | 'block' | 'cell' | 'section' | 'inside'> & { first: string | null };

/// The data the card of the version the work runs on names, in its order, those of its sections included, each as the
/// window draws it now.
export function cardData(page: Pick<WorkPage, 'outline' | 'blocks' | 'questions' | 'summary'>): CardDatum[] {
  const cells = page.outline.cells;
  const of = (block: string): Pick<CardDatum, 'kind' | 'block' | 'cell'> => {
    const asks = cells.find((c) => c.questions === block);
    if (asks !== undefined) return { kind: 'questions', block, cell: asks.id };
    const spoken = cells.find((c) => c.words?.block === block);
    if (spoken !== undefined) return { kind: 'words', block, cell: spoken.id };
    // The one cell that wrote every version that holds something, as the engine says it; made-up data, which does not
    // say it, gives every version, each written by a cell by its runs, or by the owner or the outside.
    const given = page.blocks.find((b) => b.name === block)?.writer;
    if (given !== undefined) return { kind: 'text', block, cell: given };
    const writers = [...new Set(versionsShown(page, block).map((v) => (v.by.kind === 'run' ? v.by.cell : null)))];
    return { kind: 'text', block, cell: writers.length === 1 ? writers[0] : null };
  };
  const data = page.outline.card.flatMap((entry): Placed[] => {
    if (typeof entry === 'string') {
      return entry.startsWith(PART_MARK) ? [] : [{ ...of(entry), section: null, first: null, inside: false }];
    }
    // default: a section with no data, which the compiler refuses, has no first datum.
    const first = entry.data.at(0) ?? null;
    return entry.data.map((block, i) => ({ ...of(block), section: entry.title, first, inside: i > 0 }));
  });
  // The cells whose questions the card names, and the cells with a question that waits for an answer.
  const asking = new Set(data.flatMap((d) => (d.kind === 'questions' && d.cell !== null ? [d.cell] : [])));
  // default: a work read with no questions has none that waits.
  const waiting = new Set((page.questions ?? []).filter(unanswered).map((q) => q.cell));
  // The words blocks with a reply the owner has not read.
  // default: a summary that says nothing unread has none.
  const unread = new Set((page.summary.unreadMessages ?? []).flatMap((r) => (r.kind === 'reply' ? [r.block] : [])));
  // Whether a text stands, by the rules above.
  const textStands = (d: Placed): boolean => {
    if (d.cell !== null && waiting.has(d.cell)) return true;
    if (d.inside && d.first !== null) {
      const at = latestAt(page, d.block);
      const first = latestAt(page, d.first);
      return at !== null && (first === null || at > first);
    }
    return d.cell === null || !asking.has(d.cell);
  };
  const texts = new Map(data.filter((d) => d.kind === 'text').map((d) => [d.block, textStands(d)]));
  const stands = (d: Placed): boolean => {
    switch (d.kind) {
      case 'text':
        // default: every text was worked out above, so none is missing.
        return texts.get(d.block) ?? true;
      case 'questions':
        return d.cell === null || !asking.has(d.cell) || waiting.has(d.cell);
      case 'words':
        return (
          d.cell === null ||
          !asking.has(d.cell) ||
          waiting.has(d.cell) ||
          unread.has(d.block) ||
          // default: every text was worked out above, so none is missing.
          data.some((t) => t.kind === 'text' && t.cell === d.cell && (texts.get(t.block) ?? false))
        );
    }
  };
  return data.map(
    (d): CardDatum => ({
      kind: d.kind,
      block: d.block,
      cell: d.cell,
      section: d.section,
      inside: d.inside,
      stands: stands(d),
    }),
  );
}

/// The data the card names that are texts, in its order: what the window draws as the body's sections of text.
export const textsOf = (page: Pick<WorkPage, 'outline' | 'blocks' | 'questions' | 'summary'>): string[] =>
  cardData(page).flatMap((d) => (d.kind === 'text' ? [d.block] : []));

/// A change in the item's record, as the window draws it: when, who made it, what it did and why, as whoever made it
/// said; none where nothing was said or it was not kept.
export interface ChangeDone {
  key: string;
  time: number;
  by: Actor | null;
  what: ChangePiece[];
  why: string | null;
}

/// The entries of a page of the item's record (`RecordPart`), newest first, those made at one time its steps first, then
/// its changes, then its adding: its adding where the page reaches it, each change made to the item, and each thing a
/// person did to its work (a pause, a letting on, a cancel, an end outside the engine, a reopen, a text written, a cell
/// let go past its limit), each with who did it and why. What the engine or the outside did to the work is its
/// history's, not the item's record, and the engine leaves it out of the page.
export function changesDone(record: RecordPart): ChangeDone[] {
  // Each entry with what orders the entries made at one time: the adding first, then the changes by their numbers, then
  // the steps by their places.
  const out: [ChangeDone, number, number][] = [];
  if (record.added !== null) {
    // default: who added an item before who did it was kept is not known.
    const by = record.first.by ?? null;
    out.push([{ key: 'added', time: record.added, by, what: ADDED_PIECES, why: null }, 0, 0]);
  }
  for (const { number, change } of record.changes) {
    // default: who made a change before who did it was kept is not known.
    const by = change.by ?? null;
    const what = changedPieces(change.what);
    out.push([{ key: `change ${number}`, time: change.time, by, what, why: change.why }, 1, number]);
  }
  for (const step of record.steps) {
    if (step.kind === 'run') continue;
    const what = steppedPieces(step);
    if (what === null) continue;
    // default: who did a step before who did it was kept is not known.
    const by = step.actor ?? null;
    // default: a step that keeps no reason of its own says none.
    const why = step.kind === 'session' ? (step.reason ?? null) : 'why' in step ? (step.why ?? null) : null;
    out.push([{ key: `step ${step.at}`, time: step.time, by, what, why: why === '' ? null : why }, 2, step.at]);
  }
  return out.sort((a, b) => b[0].time - a[0].time || b[1] - a[1] || b[2] - a[2]).map(([change]) => change);
}

/// The versions of a datum that hold something, as the engine says (`Version.empty`), in the order they were written:
/// the last is the one its section shows.
export const versionsShown = (page: Pick<WorkPage, 'blocks'> | null, block: string): Version[] =>
  // default: a work not read yet, or a datum with no version, has none to show.
  (page?.blocks.find((b) => b.name === block)?.versions ?? []).filter((v) => !v.empty).sort((a, b) => a.at - b.at);
