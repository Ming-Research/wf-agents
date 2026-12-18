// A page of an item's record worked out of the item and its work's steps as the engine works it out (`web::record`),
// for made-up data and the tests: its adding, the changes made to it, and each thing a person did to its work; the
// latest entries made before a time, and every other made at the time of the oldest of them. Pure.

import {
  byAPerson as writtenByAPerson,
  type ItemHistory,
  RECORD_PAGE,
  type RecordAsked,
  type RecordPart,
  type Step,
} from '../works-api';

/// An item as its record is worked out of: when it was added, what it was then and each change made to it since.
export type Recorded = { added: number; history: ItemHistory };

/// Whether a step of a work is a thing a person did to it, which its item's record holds: a pause a person made, but
/// the one a reopen makes in the moment of it, at the place after the reopen's, which is the reopen's; a letting on; a
/// text the owner wrote; a cell let go on; a cancel, an end outside the engine and a reopen.
function byAPerson(step: Step, steps: readonly Step[]): boolean {
  switch (step.kind) {
    case 'paused':
      return step.by === 'owner' && !steps.some((s) => s.kind === 'reopened' && s.at + 1 === step.at);
    case 'wrote':
      return writtenByAPerson(step.by);
    case 'session':
      return step.why.kind === 'architect';
    case 'resumed':
    case 'ownerWaitWithdrawn':
    case 'cancelled':
    case 'mergedOutside':
    case 'reopened':
    case 'releaseExchange':
    case 'letGo':
      return true;
    default:
      return false;
  }
}

/// The page of the record of an item with these steps of its work, as the engine gives it for what is asked.
export function recordPartOf(
  item: Recorded,
  steps: readonly Step[],
  asked: RecordAsked = {},
): RecordPart {
  // Each entry by its time, then by what it is (the adding, a change, a step) and its place among those.
  type Entry = { time: number; rank: number; n: number };
  const entries: Entry[] = [
    { time: item.added, rank: 0, n: 0 },
    ...item.history.changes.map((c, i) => ({ time: c.time, rank: 1, n: i })),
    ...steps.flatMap((s, i) => (byAPerson(s, steps) ? [{ time: s.time, rank: 2, n: i }] : [])),
  ].sort((a, b) => a.time - b.time || a.rank - b.rank || a.n - b.n);
  const below = entries.filter((e) => asked.before === undefined || e.time < asked.before).length;
  // default: a page with no count asked for holds as many entries as a page holds.
  let from = Math.max(0, below - (asked.count ?? RECORD_PAGE));
  if (from < below) {
    const oldest = entries[from].time;
    while (from > 0 && entries[from - 1].time === oldest) from -= 1;
  }
  const page = entries.slice(from, below);
  return {
    first: item.history.first,
    added: page.some((e) => e.rank === 0) ? item.added : null,
    changes: page.flatMap((e) => (e.rank === 1 ? [{ number: e.n + 1, change: item.history.changes[e.n] }] : [])),
    steps: page.flatMap((e) => (e.rank === 2 ? [steps[e.n]] : [])).sort((a, b) => a.at - b.at),
    entries: entries.length,
    earlier: from > 0 ? { before: entries[from].time, entries: from } : null,
  };
}
