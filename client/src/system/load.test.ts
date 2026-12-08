import { describe, expect, it } from 'vitest';

import type { LoadDay, Recorded, RouteLoad } from './api';
import { failedCellWords } from '../works/words';
import { loopWords, meanWords, millis, percent, processorWords, slowestFirst, summed } from './load';

const recorded = (over: Partial<Recorded> = {}): Recorded => ({
  minutes: 10,
  spanMs: 600_000,
  requests: 100,
  failures: 3,
  aborted: 1,
  totalMs: 50_000,
  cpuMs: 300_000,
  busiestCpuMilli: 1_500,
  loopBusyMs: 150_000,
  loopLongestMs: 2_400,
  ...over,
});

const day = (at: number, r: Recorded | null): LoadDay => ({
  day: at,
  occupancy: { takingAvg: 0, takingPeak: 0, runningAvg: 0, runningPeak: 0, slots: 3, recorded: true },
  recorded: r,
});

describe('what the Load part says', () => {
  it('says a time in its own unit and a share of a whole as a whole percent, and none where there is no whole', () => {
    expect(millis(12)).toBe('12 ms');
    expect(millis(4_700)).toBe('4.7 s');
    expect(millis(75_000)).toBe('1m 15s');
    expect(percent(65, 100)).toBe('65%');
    expect(percent(0, 0)).toBe('not kept');
    expect(meanWords(50_000, 100)).toBe('500 ms');
    expect(meanWords(0, 0)).toBe('none');
  });

  it('sums the days that were sampled, takes the busiest minute and the longest thing of the greatest, and is none where no day was', () => {
    expect(summed([day(1, null), day(2, null)])).toBeNull();
    const sum = summed([
      day(3, recorded()),
      day(2, null),
      day(1, recorded({ requests: 50, failures: 0, aborted: 0, busiestCpuMilli: 2_500, loopLongestMs: 900 })),
    ]);
    expect(sum).toEqual({
      minutes: 20,
      spanMs: 1_200_000,
      requests: 150,
      failures: 3,
      aborted: 1,
      totalMs: 100_000,
      cpuMs: 600_000,
      busiestCpuMilli: 2_500,
      loopBusyMs: 300_000,
      loopLongestMs: 2_400,
    });
  });

  it('says the processor and the loop of a day as shares of the time sampled, and what failed with what was given up', () => {
    expect(processorWords(recorded())).toBe('50% avg, 150% at most');
    expect(loopWords(recorded())).toBe('25% busy, 2.4 s at most');
    expect(failedCellWords(3, 0)).toBe('3');
    expect(failedCellWords(3, 1)).toBe('3 + 1 given up');
  });

  it('puts the route that took longest on average first, those alike by name, and a route none was answered of last', () => {
    const route = (name: string, requests: number, totalMs: number, method = 'GET'): RouteLoad => ({
      method,
      route: name,
      requests,
      failures: 0,
      aborted: 0,
      totalMs,
      maxMs: 0,
    });
    const ordered = slowestFirst([
      route('/b', 10, 1_000),
      route('/never', 0, 0),
      route('/c', 1, 5_000),
      route('/a', 10, 1_000),
      route('/a', 10, 1_000, 'POST'),
    ]);
    expect(ordered.map((r) => `${r.method} ${r.route}`)).toEqual(['GET /c', 'GET /a', 'POST /a', 'GET /b', 'GET /never']);
  });
});
