// What the system's view works out from what it reads, apart from how it draws it: where each work stands now, as the
// owner acts on it; where the span the view counts over starts; what the span's merges and rounds add up to; and the
// rounds sent back, by item.

import type { Period } from '../route';
import type { Spent, Summary, Unmet } from '../works-api';
import { waitsOnOwner } from '../works/waiting';
import { stateOf } from '../works/words';
import type { Counted, ItemSentBack, Merged, SentBack, System, Whole } from './api';

/// Where a work stands now, as the owner acts on it, each work in one place: it is stuck at a fault, or stalled, no
/// cell able to move it on; its state cannot be worked out, though the engine goes on with it; it waits for the owner,
/// as the engine's one list of it says; a round of it runs; its next round is due, as soon as a slot is free or the
/// pause of the work is lifted; it waits for what another gives; it is idle, at its last cell with nothing new to run
/// it; it is paused by the engine, and what waits on the owner is not it; its item is on hold; its item is out of the
/// running scope; it is paused and no round of it has begun. What needs the owner comes first.
export const STANDINGS = [
  'stuck',
  'broken',
  'owner',
  'running',
  'due',
  'others',
  'idle',
  'paused',
  'onHold',
  'outOfScope',
  'notStarted',
] as const;
export type Standing = (typeof STANDINGS)[number];
/// The standings the view draws a tile for: the running ones are in their own list of the rounds under way, not among the tiles.
export type ShownStanding = Exclude<Standing, 'running'>;

/// Where a work stands now; none once it has ended.
export function standingOf(work: Summary): Standing | null {
  const now = work.now;
  if (waitsOnOwner(work)) return 'owner';
  const { which } = stateOf(work);
  if (which === 'notStarted' || which === 'idle' || which === 'onHold' || which === 'outOfScope') return which;
  switch (now.kind) {
    case 'merged':
    case 'completed':
    case 'cancelled':
      return null;
    case 'fault':
      return 'stuck';
    case 'broken':
      return 'broken';
    case 'paused':
      return 'paused';
    case 'onHold':
      return 'onHold';
    case 'outOfScope':
      return 'outOfScope';
    case 'round':
      return 'running';
    case 'waits':
      return now.on.every((w) => w.kind === 'slot') ? 'due' : 'others';
    case 'next':
      return 'due';
    case 'stalled':
      return 'stuck';
  }
}

/// The weeks the view counts over, each by its Monday's midnight in the browser's time zone, the earliest first: the
/// week under way; the four to its end; or every week from the one `earliest` falls in, which is the earliest thing
/// the engine recorded, to the week under way. The browser knows when its clocks change, so a week begins at midnight
/// whatever the offset from UTC was then.
export function weekStarts(period: Period, now: number, earliest: number | null = null): number[] {
  const monday = (at: number) => {
    const d = new Date(at);
    d.setHours(0, 0, 0, 0);
    d.setDate(d.getDate() - ((d.getDay() + 6) % 7));
    return d;
  };
  const last = monday(now);
  const first =
    period === 'week'
      ? monday(now)
      : period === '4w'
        ? new Date(last.getFullYear(), last.getMonth(), last.getDate() - 21)
        // default: with no earliest thing recorded the span begins in the week under way.
        : monday(Math.min(earliest ?? now, now));
  const starts: number[] = [];
  for (const d = first; d.getTime() <= last.getTime(); d.setDate(d.getDate() + 7)) starts.push(d.getTime());
  return starts;
}

/// When the week after the one under way begins: its Monday's midnight in the browser's time zone.
export function nextWeekStart(now: number): number {
  const d = new Date(weekStarts('week', now)[0]);
  d.setDate(d.getDate() + 7);
  return d.getTime();
}

/// The share of the tokens sent that were read from the cache, from 0 to 1; none where nothing was sent.
export function cacheShare(spent: Spent): number | null {
  const sent = spent.inputTokens + spent.cacheWrittenTokens + spent.unsplitTokens + spent.cachedTokens;
  return sent === 0 ? null : spent.cachedTokens / sent;
}

/// A share as a percentage, whole.
export function percent(share: number): string {
  return `${Math.round(share * 100)}%`;
}

/// How long the merges took on average from their first round, and what one cost; none where none merged.
export function mergeAverages(merged: Merged[]): { tookMs: number | null; usdMicros: number } | null {
  if (merged.length === 0) return null;
  const timed = merged.filter((m) => m.from !== null);
  const tookMs =
    // default: the list holds only merges with a `from`, so `m.at` is for the type only.
    timed.length === 0 ? null : Math.round(timed.reduce((sum, m) => sum + (m.at - (m.from ?? m.at)), 0) / timed.length);
  return { tookMs, usdMicros: Math.round(merged.reduce((sum, m) => sum + m.spent.usdMicros, 0) / merged.length) };
}

/// What the span spent in all, the rounds that ended in it and the keep-warm pings, whatever they were for: the works that
/// did not merge, the rounds sent back and the rounds that failed among them, for each work merged in it; none where
/// none merged. What the merged works cost themselves is [`mergeAverages`]'s, over their whole lives.
export function spentPerMerge(spent: Spent, merged: number): number | null {
  return merged === 0 ? null : spent.usdMicros / merged;
}

/// The names counted, the most first, and of as many the first by name.
function countedOf(counts: Map<string, number>): Counted[] {
  return [...counts]
    .map(([name, rounds]) => ({ name, rounds }))
    .sort((a, b) => b.rounds - a.rounds || a.name.localeCompare(b.name));
}

/// A reason as it is counted: its key, and the block or the name it is about where it has one, as `not_handed_in code`.
function reasonOf(u: Unmet): string {
  // default: an unmet value names its block, else its name, and one that names neither is counted by its key alone.
  const about = u.values.find((v) => v.name === 'block') ?? u.values.find((v) => v.name === 'name');
  return about === undefined ? u.key : `${u.key} ${about.value}`;
}

/// The rounds sent back, by item: the items most sent back first, and of as many the one sent back latest first. A
/// reason a round was told more than once, of one block, counts that round once.
export function sentBackByItem(list: SentBack[]): ItemSentBack[] {
  const by = new Map<number, SentBack[]>();
  // default: the first round sent back of an item has none before it.
  for (const round of list) by.set(round.item, [...(by.get(round.item) ?? []), round]);
  const items = [...by].map(([item, rounds]): ItemSentBack => {
    const latest = rounds.reduce((a, b) => (b.began > a.began ? b : a));
    const reasons = new Map<string, number>();
    const cells = new Map<string, number>();
    for (const round of rounds) {
      // default: the first time a reason is met it has been counted none.
      for (const key of new Set(round.unmet.map(reasonOf))) reasons.set(key, (reasons.get(key) ?? 0) + 1);
      // default: the first round of a cell has none counted before it.
      cells.set(round.cell, (cells.get(round.cell) ?? 0) + 1);
    }
    return {
      item,
      work: latest.work,
      rounds: rounds.length,
      reasons: countedOf(reasons),
      cells: countedOf(cells),
      spent: summed(rounds),
      underWay: rounds.filter((r) => r.spent === null).length,
      latest: latest.began,
    };
  });
  return items.sort((a, b) => b.rounds - a.rounds || b.latest - a.latest);
}

/// What a list of things that took something took, together.
export function summed(list: { spent: Spent | null }[]): Spent {
  const sum: Spent = {
    usdMicros: 0,
    inputTokens: 0,
    cacheWrittenTokens: 0,
    unsplitTokens: 0,
    cachedTokens: 0,
    outputTokens: 0,
    workingMs: 0,
    rounds: 0,
  };
  for (const { spent } of list) {
    if (spent === null) continue;
    sum.usdMicros += spent.usdMicros;
    sum.inputTokens += spent.inputTokens;
    sum.cacheWrittenTokens += spent.cacheWrittenTokens;
    sum.unsplitTokens += spent.unsplitTokens;
    sum.cachedTokens += spent.cachedTokens;
    sum.outputTokens += spent.outputTokens;
    sum.workingMs += spent.workingMs;
    sum.rounds += spent.rounds;
    // What was spent is more than `usdMicros` says, by an amount not known, wherever any of what is summed says so.
    // default: nothing summed yet has no unpriced spend.
    if (spent.unpriced) sum.unpriced = (sum.unpriced ?? 0) + spent.unpriced;
    // default: nothing summed yet has no tokens not all known.
    if (spent.uncounted) sum.uncounted = (sum.uncounted ?? 0) + spent.uncounted;
  }
  return sum;
}

/// What the engine works out of a span's long lists as wholes (`Whole`), for a span whose lists are whole, as the
/// page's made-up spans are: the engine works it out before it cuts each list.
export function wholeOf(s: Omit<System, 'whole'>): Whole {
  const byItem = sentBackByItem(s.sentBack);
  return {
    counts: {
      merged: s.merged.length,
      cancelled: s.cancelled.length,
      added: s.added.length,
      sentBack: s.sentBack.length,
      failed: s.failed.length,
      byWork: s.byWork.length,
      past: s.past.length,
      leftBehind: s.leftBehind.length,
      sentBackItems: byItem.length,
    },
    mergedAverage: mergeAverages(s.merged),
    sentBackSpent: summed(s.sentBack),
    failedSpent: summed(s.failed),
    sentBackByItem: byItem,
  };
}
