// What the Waited part of the system's view says, apart from how it draws it: the causes a work stopped for, in the order
// the tiles and the week table list them, and the figures the tiles and the table are made of. Its words are in the
// catalogue.

import { crowdWords, duration, endedStopsWords, NONE_WORD, takingTitleWords } from '../works/words';
import type { Occupancy, Stopped, WaitReason, Waited, WaitedBy, Week } from './api';

/// The causes, in the order the engine counts them and the tiles and the week table list them: what waits on the owner
/// first.
export const WAIT_REASONS: WaitReason[] = ['owner', 'items', 'slot', 'turn', 'paused'];
export const OUTSIDE_WAIT_REASONS: WaitReason[] = ['usageLimit', 'offline', 'unavailable', 'hostLimit', 'hostFault', 'noRunner'];
const REASONS = [...WAIT_REASONS, ...OUTSIDE_WAIT_REASONS];

/// How long a stretch took, or that it took none.
export function took(ms: number): string {
  return ms === 0 ? NONE_WORD : duration(ms);
}

/// A tile's more: the median and the longest of the stops that ended, where any did.
export function endedWords(stopped: Stopped): string | undefined {
  if (stopped.medianMs === null || stopped.longestMs === null) return undefined;
  return endedStopsWords(stopped.medianMs, stopped.longestMs);
}

/// The cause's figures by its name, in the order of `WAIT_REASONS`.
export function waitedBy(waited: Waited, reasons = WAIT_REASONS): WaitedBy[] {
  return reasons.map(
    (reason) =>
      // default: the engine leaves out a cause with no stops, whose figures are then none, not nothing said.
      waited.by.find((by) => by.reason === reason) ?? { reason, stops: 0, totalMs: 0, medianMs: null, longestMs: null },
  );
}

/// The occupancy of a stretch in a table's cell: the slots taken on average and at most, of the slots there were.
export function takingWords(o: Occupancy): string {
  return crowdWords(o.takingAvg, o.takingPeak, o.slots, o.recorded);
}

/// What the occupancy of a stretch counts, said on pointing at it, and that the engine kept the slots only from some time
/// where it did not keep them over the whole stretch.
export function takingTitle(o: Occupancy): string {
  return takingTitleWords(o.recorded);
}

/// What a week's row of the table says of each cause, in the order of `WAIT_REASONS`, as how long, or none.
export function weekCells(week: Week, reasons = WAIT_REASONS): string[] {
  // default: the engine gives a total for every cause, a cause with no waits being 0; the 0 is for the indexing type.
  return reasons.map((reason) => (week.waited === undefined ? '' : took(week.waited.totalMs[REASONS.indexOf(reason)] ?? 0)));
}
