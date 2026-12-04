// What the Load part of the system's view says, apart from how it draws it: the words of its tiles and table heads, and
// the figures they are made of, worked out of what the engine says of each day and each route.

import { duration } from '../works/words';
import type { LoadDay, Recorded, RouteLoad } from './api';
import { crowdWords } from './waited';

/// How many days the table lists, the latest first: the earlier days of a long span are counted in the tiles above.
export const LOAD_DAYS_SHOWN = 14;

/// The words the part says: its tiles, the heads of its tables and what it says where it does not know.
export const LOAD_WORDS = {
  requests: 'Requests',
  requestsTitle: "The requests the pages made of the engine in the sampled minutes, answered, failed (answered with a fault of the engine's) and given up before any answer",
  failed: 'failed',
  failedHead: 'Failed',
  longestHead: 'Longest',
  longestTitle: 'How long the slowest answered request of the route took, from the engine taking it to giving the answer',
  givenUp: 'given up',
  answer: 'Answer',
  answerTitle: 'How long an answered request took on average, from the engine taking it to giving the answer, which includes what it waited for in the engine\'s loop; a page that reads and draws it takes longer',
  longest: 'longest',
  processor: 'Processor',
  processorTitle: "The processor the engine's own process used, as a share of one core, on average over the sampled minutes; the programs it runs are not counted",
  busiest: 'in the busiest minute',
  loop: 'Loop busy',
  loopTitle: 'How much of the sampled time the engine\'s loop was busy taking what came to it, and the longest it took one thing in a minute: the pages\' reads wait in its one queue',
  longestThing: 'longest thing',
  routes: 'Routes',
  routesTitle: 'The routes the pages asked of the engine in the span; press the tile to list them with how each went',
  routesLabel: 'Routes asked of',
  daysHead: 'Day by day',
  none: 'none',
  avg: 'avg',
  busy: 'busy',
  atMost: 'at most',
  plus: '+',
  day: 'Day',
  slots: 'Slots taken',
  running: 'Works running',
  runningTitle: 'How many works had a round or a tool running on the day, on average and at most at once',
  failedTitle: 'How many requests were answered with a fault of the engine\'s, and how many were given up before any answer was given',
  notKept: 'not kept',
  noRoutes: 'No route was asked of in the sampled minutes.',
  unreadable: 'The samples of the engine\'s load could not be read',
  route: 'Route',
  method: 'Method',
  more: 'the earliest',
  partial: 'Minutes with no sample, where the engine did not run, are in none of these figures; a day says how many it was sampled for.',
  minutes: 'Sampled',
  minutesTitle: 'How many minutes of the day the engine sampled itself: it keeps no sample of a minute it did not run',
};

/// A count of milliseconds, in its own unit: `12 ms`, `4.7 s`, and then as a duration.
export function millis(ms: number): string {
  if (ms < 1000) return `${Math.round(ms)} ms`;
  if (ms < 10_000) return `${(ms / 1000).toFixed(1)} s`;
  return duration(ms);
}

/// A share of a whole, in whole percents; a part of no whole is none, not nought.
export function percent(part: number, whole: number): string {
  return whole === 0 ? LOAD_WORDS.notKept : `${Math.round((part / whole) * 100)}%`;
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
  return `${percent(r.cpuMs, r.spanMs)} ${LOAD_WORDS.avg}, ${Math.round(r.busiestCpuMilli / 10)}% ${LOAD_WORDS.atMost}`;
}

/// The loop in a cell: the share of the sampled time it was busy, and the longest it took one thing in a minute.
export function loopWords(r: Recorded): string {
  return `${percent(r.loopBusyMs, r.spanMs)} ${LOAD_WORDS.busy}, ${millis(r.loopLongestMs)} ${LOAD_WORDS.atMost}`;
}

/// The note under the day table of the days it leaves out: how many, and that they are the earliest.
export function moreDaysWords(count: number): string {
  return `and ${count} more days, ${LOAD_WORDS.more}`;
}

/// What failed in a cell: how many were answered with a fault, and how many were given up before any answer.
export function failedWords(failures: number, aborted: number): string {
  return aborted === 0 ? `${failures}` : `${failures} ${LOAD_WORDS.plus} ${aborted} ${LOAD_WORDS.givenUp}`;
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
