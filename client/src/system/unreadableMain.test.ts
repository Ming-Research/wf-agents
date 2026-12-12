import { describe, expect, it } from 'vitest';

import type { RedMain, UnreadableMain } from './api';
import { mainEntries, unreadableMainWords } from './unreadableMain';

const SINCE = Date.UTC(2026, 10, 25, 14, 3);

function unreadable(over: Partial<UnreadableMain> = {}): UnreadableMain {
  return { project: 'Firn-wf', since: SINCE, why: 'GitHub answered 502', ...over };
}

function red(over: Partial<RedMain> = {}): RedMain {
  return {
    project: 'Firn-wf',
    since: SINCE,
    tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
    waiting: [184],
    ...over,
  };
}

describe('the words of a project whose main head could not be read', () => {
  it('say since when it has not been read and why the latest look failed', () => {
    const said = unreadableMainWords(unreadable());
    expect(said).toContain('the head has not been read since');
    expect(said).toContain('GitHub answered 502');
  });
});

describe('what is said of each project main', () => {
  it('is nothing where no project is red or unreadable', () => {
    expect(mainEntries([], [])).toEqual([]);
  });

  it('is one entry for a project that is red and unreadable, with both facts, and one for each other project in order', () => {
    const entries = mainEntries(
      [red(), red({ project: 'Zed' })],
      [unreadable(), unreadable({ project: 'Alpha', why: 'no network' })],
    );
    expect(entries.map((entry) => entry.project)).toEqual(['Alpha', 'Firn-wf', 'Zed']);
    const [alpha, firn, zed] = entries;
    expect(alpha.said).toBe(unreadableMainWords(unreadable({ project: 'Alpha', why: 'no network' })));
    expect(firn.said).toContain('firn_runs_scripts fails on its head');
    expect(firn.said).toContain('the head has not been read since');
    expect(zed.said).not.toContain('has not been read');
  });

  it('is an entry for a project whose main is red on a check alone, no test failing', () => {
    const [entry] = mainEntries([red({ project: 'Lint', tests: [], checks: [{ name: 'lint', head: 'abc123' }] })], []);
    expect(entry.project).toBe('Lint');
    expect(entry.said).toContain('lint fails on its head abc123');
  });

  it('is an entry for a project whose main is red on a full workflow alone, no test or check failing', () => {
    const [entry] = mainEntries([red({ project: 'Gate', tests: [], workflows: [{ name: 'gate.yml', head: 'abc123' }] })], []);
    expect(entry.project).toBe('Gate');
    expect(entry.said).toContain('gate.yml fails on its head abc123');
  });

  it('is nothing for a project red on a nightly workflow alone, with no test failing on its head, and its head read', () => {
    const nightlyAlone = red({
      project: 'Night',
      tests: [],
      waiting: [],
      nightly: [
        {
          workflow: 'nightly.yml',
          url: 'https://github.example/actions/runs/77',
          commit: '0123456789abcdef0123',
          ended: SINCE,
          jobs: [],
          failed: [],
          unbuilt: [],
        },
      ],
    });
    expect(mainEntries([nightlyAlone], [])).toEqual([]);
    const both = mainEntries([nightlyAlone], [unreadable({ project: 'Night' })]);
    expect(both).toEqual([{ project: 'Night', said: unreadableMainWords(unreadable({ project: 'Night' })) }]);
  });
});
