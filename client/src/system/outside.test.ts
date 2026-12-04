import { describe, expect, it } from 'vitest';

import type { OutsideMain } from './api';
import { byWords, cannotWords, commitRows, mergeRows, notByRows, outsideTotals, pullsWords, untoldWords } from './outside';

const AT = Date.UTC(2026, 10, 25, 14, 3);

function main(over: Partial<OutsideMain> = {}): OutsideMain {
  return { project: 'Firn-wf', untold: [], commits: [], unreachable: [], ...over };
}

const commit = (sha: string, time: number, pulls: number[] = []) => ({ sha, time, author: 'Ada', subject: 'Fix', pulls });
const merge = (work: number, at: number, by: 'engine' | 'outside' = 'outside') => ({ work, item: work, at, pull: 9, by });
const notBy = (sha: string, time: number) => ({
  sha,
  time,
  author: 'Ada <ada@example.org>',
  committer: 'GitHub <noreply@github.com>',
  subject: 'Merge',
});

describe('what the System view says of the commits outside the flow', () => {
  it('sums the commits, the merges and the commits not by the identity over the projects the engine can say them of, and names the ones it cannot', () => {
    const totals = outsideTotals([
      main({ commits: [commit('a', 1), commit('b', 2)], unreachable: [merge(1, 1)], notBy: [notBy('d', 1)] }),
      main({ project: 'Other', commits: [commit('c', 3)] }),
      main({ project: 'Local', cannot: { kind: 'without' } }),
    ]);
    expect([totals.commits, totals.merges, totals.notBy, totals.cannot.map((m) => m.project)]).toEqual([3, 1, 1, ['Local']]);
  });

  it('puts the latest commit not by the identity first over the projects, and counts none of an engine that does not say', () => {
    const rows = notByRows([main({ notBy: [notBy('a', 1), notBy('b', 5)] }), main({ project: 'Other', notBy: [notBy('c', 3)] }), main({ project: 'Old' })]);
    expect(rows.map((r) => `${r.project}/${r.commit.sha}`)).toEqual(['Firn-wf/b', 'Other/c', 'Firn-wf/a']);
    expect(outsideTotals([main({ project: 'Old' })]).notBy).toBe(0);
  });

  it('says why a project cannot be said of, and the works the count does not reach back past', () => {
    expect(cannotWords({ kind: 'without' })).toContain('no pull requests');
    const said = cannotWords({ kind: 'unreadable', since: AT, why: 'git failed' });
    expect(said).toContain('have not been read since');
    expect(said).toContain('git failed');
    expect(untoldWords(main())).toBeNull();
    const untold = [{ work: 1, item: 1, at: AT }];
    expect(untoldWords(main({ untold, since: AT }))).toMatch(/^1 work the engine merged has no pull request kept, so commits are counted from \d\d-\d\d \d\d:\d\d$/);
    expect(untoldWords(main({ untold: [...untold, { work: 2, item: 2, at: AT }], since: AT }))).toContain('2 works the engine merged have no');
  });

  it('puts the latest first over the projects, and says the pull requests a commit came in by or that it came in by none', () => {
    const rows = commitRows([
      main({ commits: [commit('a', 1), commit('b', 5)] }),
      main({ project: 'Other', commits: [commit('c', 3)] }),
    ]);
    expect(rows.map((r) => `${r.project}/${r.commit.sha}`)).toEqual(['Firn-wf/b', 'Other/c', 'Firn-wf/a']);
    expect(pullsWords(commit('a', 1))).toBe('none');
    expect(pullsWords(commit('a', 1, [3, 4]))).toBe('pull request 3, pull request 4');
    const merges = mergeRows([
      main({ unreachable: [merge(1, 1), merge(2, 4, 'engine')] }),
      main({ project: 'Other', unreachable: [merge(3, 2)] }),
    ]);
    expect(merges.map((r) => r.merge.work)).toEqual([2, 3, 1]);
    expect(byWords(merge(1, 1, 'engine'))).toBe('the engine merged it');
    expect(byWords(merge(1, 1))).toBe('its item was ended as merged outside the engine');
  });
});
