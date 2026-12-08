// What the Load part of the system's view says, apart from how it draws it: the figures its tiles and table are made of,
// worked out of what the engine says of each day and each route. Its words are in the catalogue.

import { crowdWords, duration, LOAD_WORDS, loopCellWords, processorCellWords, SYSTEM_SHARED_WORDS } from '../works/words';
import type { LoadDay, Recorded, RouteLoad } from './api';

/// How many days the table lists, the latest first: the earlier days of a long span are counted in the tiles above.
export const LOAD_DAYS_SHOWN = 14;

/// A count of milliseconds, in its own unit: `12 ms`, `4.7 s`, and then as a duration.
export function millis(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  if (ms < 10_000) return `${(ms / 1000).toFixed(1)} s`;
  return duration(ms);
}

/// A share of a whole, in whole percents; a part of no whole is none, not nought.
export function percent(part: number, whole: number): string {
  return whole === 0 ? SYSTEM_SHARED_WORDS.notKept : `${Math.round((part / whole) * 100)}%`;
}

/// How long an answered request took on average, where any was answered.
export function meanMs(totalMs: number, requests: number): number | null {
  return requests === 0 ? null : totalMs / requests;
}

/// The mean answer in a cell, or that no request was answered.
export function meanWords(totalMs: number, requests: number): string {
  const mean = meanMs(totalMs, requests);
  return mean === null ? LOAD_WORDS.none : millis(mean);
}

/// What the days that have samples say, summed; none where none has.
export function summed(days: LoadDay[]): Recorded | null {
  const kept = days.flatMap((day) => (day.recorded === null ? [] : [day.recorded]));
  if (kept.length === 0) return null;
  const sum = (pick: (r: Recorded) => number) => kept.reduce((total, r) => total + pick(r), 0);
  const most = (pick: (r: Recorded) => number) => kept.reduce((top, r) => Math.max(top, pick(r)), 0);
  return {
    minutes: sum((r) => r.minutes),
    spanMs: sum((r) => r.spanMs),
    requests: sum((r) => r.requests),
    failures: sum((r) => r.failures),
    aborted: sum((r) => r.aborted),
    totalMs: sum((r) => r.totalMs),
    cpuMs: sum((r) => r.cpuMs),
    busiestCpuMilli: most((r) => r.busiestCpuMilli),
    loopBusyMs: sum((r) => r.loopBusyMs),
    loopLongestMs: most((r) => r.loopLongestMs),
  };
}

/// The processor in a cell: the share of one core on average, and in the busiest minute.
export function processorWords(r: Recorded): string {
  return processorCellWords(percent(r.cpuMs, r.spanMs), `${Math.round(r.busiestCpuMilli / 10)}%`);
}

/// The loop in a cell: the share of the sampled time it was busy, and the longest it took one thing in a minute.
export function loopWords(r: Recorded): string {
  return loopCellWords(percent(r.loopBusyMs, r.spanMs), millis(r.loopLongestMs));
}

/// The routes with the slowest on average first, which is the one to look at; those with the same mean in the order of
/// their method and route. A route with no answered request has no mean and comes last.
export function slowestFirst(routes: RouteLoad[]): RouteLoad[] {
  // default: a route with no answered request has no mean, and -1 puts it below every mean, which is never negative.
  const mean = (r: RouteLoad) => meanMs(r.totalMs, r.requests) ?? -1;
  return [...routes].sort(
    (a, b) => mean(b) - mean(a) || a.route.localeCompare(b.route) || a.method.localeCompare(b.method),
  );
}

/// How many slots were held and how many works ran on a day, as a cell of the table says them.
export function dayCrowds(day: LoadDay): { slots: string; running: string } {
  return {
    slots: crowdWords(day.occupancy.takingAvg, day.occupancy.takingPeak, day.occupancy.slots, day.occupancy.recorded),
    running: crowdWords(day.occupancy.runningAvg, day.occupancy.runningPeak),
  };
}
