// The item's record of changes as the item's window holds it, read a page at a time from the engine (`RecordPart`): the
// latest page as its section is opened; the page before the oldest held at a press; and, while the section stays open,
// the latest entries again as the record grows, as many as are held and were made since, so that what is held stays
// and what came is added above it, up to `RECORD_MOST`, past which the latest page is read in place of what is held.
// Pure, so that what is read and what is kept are tested without drawing.

import { RECORD_MOST, RECORD_PAGE, type RecordAsked, type RecordPart } from '../works-api';
import { type ChangeDone, changesDone } from './card';

/// The record as the window holds it: the work it is of; its entries held, newest first, as the window draws them; how
/// many entries the reads held, those the window draws no row for among them; how many the record held as it was read
/// last; and what comes before the oldest held, where anything does.
export interface ChangesHeld {
  work: number;
  rows: ChangeDone[];
  held: number;
  entries: number;
  earlier: RecordPart['earlier'];
}

/// How many entries of the record a page holds.
const heldIn = (page: RecordPart): number => (page.added === null ? 0 : 1) + page.changes.length + page.steps.length;

/// What the window reads of the record of the work, whose page says it holds `entries`, or does not say yet: the
/// latest page where nothing of the work is held; nothing where the record holds as many as when it was read last, or
/// its count is not known; else the latest entries, as many as are held and were made since; past the most a page
/// holds, the latest page.
export function nextChangesRead(held: ChangesHeld | null, work: number, entries: number | null): RecordAsked | null {
  if (held === null || held.work !== work) return { count: RECORD_PAGE };
  if (entries === null || entries === held.entries) return null;
  const count = held.held + Math.max(0, entries - held.entries);
  return count <= RECORD_MOST ? { count } : { count: RECORD_PAGE };
}

/// What the window holds once a page read so is taken: a page of the latest entries replaces what was held; a page
/// before the oldest held, which a press asks for, is added under it where it was asked before the oldest held now, and
/// is dropped where what was held was replaced while it was read.
export function tookChanges(held: ChangesHeld | null, work: number, page: RecordPart, asked: RecordAsked): ChangesHeld {
  const latest = { work, rows: changesDone(page), held: heldIn(page), entries: page.entries, earlier: page.earlier };
  if (held === null || held.work !== work || asked.before === undefined) return latest;
  if (held.earlier === null || held.earlier.before !== asked.before) return held;
  return {
    ...held,
    rows: [...held.rows, ...changesDone(page)],
    held: held.held + heldIn(page),
    earlier: page.earlier,
  };
}
