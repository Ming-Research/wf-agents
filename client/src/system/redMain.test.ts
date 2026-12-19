import { describe, expect, it } from 'vitest';

import type { NightlyRed, NightlyUnknown, RedMain } from './api';
import { nightlyRedWords, nightlyReds, nightlyUnknownTone, nightlyUnknownWords, redMainWords } from './redMain';

const SINCE = Date.UTC(2026, 10, 25, 14, 3);

function red(over: Partial<RedMain> = {}): RedMain {
  return {
    project: 'Firn-wf',
    since: SINCE,
    tests: [{ unit: 'firn', name: 'firn_runs_scripts', head: 'f4e3d6c0123456789' }],
    waiting: [184, 190],
    ...over,
  };
}

describe('the words of a project whose main is red', () => {
  it('name the test, the head it fails on and how many works wait', () => {
    const said = redMainWords(red());
    expect(said).toContain('firn_runs_scripts fails on its head f4e3d6c01234,');
    expect(said).toContain('2 works wait for it to pass');
  });

  it('say that no work waits, and one work in the singular', () => {
    expect(redMainWords(red({ waiting: [] }))).toContain('no work waits for it');
    expect(redMainWords(red({ waiting: [7] }))).toContain('1 work waits for it to pass');
  });

  it('name a check that fails beside the tests, and a check alone makes main red', () => {
    const check = { name: 'lint', head: 'f4e3d6c0123456789' };
    expect(redMainWords(red({ checks: [check] }))).toContain('firn_runs_scripts, lint fail on its head f4e3d6c01234,');
    const alone = redMainWords(red({ tests: [], checks: [check] }));
    expect(alone).toContain('lint fails on its head f4e3d6c01234,');
    expect(alone).toContain('2 works wait for it to pass');
  });

  it('name a full workflow that fails after the tests and checks, and a workflow alone makes main red', () => {
    const check = { name: 'lint', head: 'f4e3d6c0123456789' };
    const workflow = { name: 'gate.yml', head: 'f4e3d6c0123456789' };
    const said = redMainWords(red({ checks: [check], workflows: [workflow] }));
    expect(said).toContain('firn_runs_scripts, lint, gate.yml fail on its head f4e3d6c01234,');
    const alone = redMainWords(red({ tests: [], workflows: [workflow] }));
    expect(alone).toContain('gate.yml fails on its head f4e3d6c01234,');
    expect(alone).toContain('2 works wait for it to pass');
  });

  it('say a test that passed and took longer than the limit as taking longer, with what it took, and not as failing', () => {
    const slow = { unit: 'web', name: 'settings > saves', head: 'f4e3d6c0123456789', overLimit: { millis: 535, limit: 200 } };
    const alone = redMainWords(red({ tests: [slow] }));
    expect(alone).toContain('settings > saves (535 ms) took longer than the limit of 200 ms for one test on its head f4e3d6c01234,');
    expect(alone).not.toContain('fail');
    const both = redMainWords(red({ tests: [red().tests[0], { ...slow, overLimit: { millis: 250 } }] }));
    expect(both).toContain(
      "firn_runs_scripts fails on its head f4e3d6c01234, and settings > saves (250 ms) took longer than the project's limit for one test on its head f4e3d6c01234,",
    );
  });

  it('count the tests past the first few', () => {
    const tests = Array.from({ length: 8 }, (_, n) => ({ unit: 'u', name: `t${n}`, head: 'abc' }));
    const said = redMainWords(red({ tests }));
    expect(said).toContain('t0, t1, t2, t3, t4 and 3 more fail on its head abc');
    expect(said).not.toContain('t5');
  });
});

function nightly(over: Partial<NightlyRed> = {}): NightlyRed {
  return {
    workflow: 'nightly.yml',
    url: 'https://github.example/actions/runs/77',
    commit: '0123456789abcdef0123',
    ended: SINCE,
    jobs: [{ name: 'sanitizers' }, { name: 'io-hosts', tail: 'error: leak detected' }],
    failed: [{ unit: 'io', name: 'reads::a_file' }],
    unbuilt: [],
    ...over,
  };
}

describe('the words of a nightly workflow that failed on main', () => {
  it('name the commit, the jobs and the tests that failed, and since when main has been red', () => {
    const said = nightlyRedWords(nightly(), SINCE);
    expect(said).toContain('failed on commit 0123456789ab, in the run that ended ');
    expect(said).toContain('failed jobs: sanitizers, io-hosts');
    expect(said).toContain('failed tests: reads::a_file');
    expect(said).toMatch(/; red since \d\d-\d\d \d\d:\d\d$/);
    expect(said).not.toContain('leak detected');
  });

  it('count the jobs and the tests past the first few, with those the engine left out of its list', () => {
    const jobs = Array.from({ length: 7 }, (_, n) => ({ name: `j${n}` }));
    const failed = Array.from({ length: 5 }, (_, n) => ({ unit: 'u', name: `t${n}` }));
    const said = nightlyRedWords(nightly({ jobs, failed, more: 4 }), SINCE);
    expect(said).toContain('failed jobs: j0, j1, j2, j3, j4 and 2 more');
    expect(said).toContain('failed tests: t0, t1, t2, t3, t4 and 4 more');
  });

  it('say that the jobs or the results could not be read, with why, and name no test that failed', () => {
    const said = nightlyRedWords(
      nightly({ jobs: [], jobsUnreadable: 'HTTP 404: Not Found', failed: [], testsUnreadable: 'the run uploaded no artifact test-results' }),
      SINCE,
    );
    expect(said).toContain('its jobs could not be read: HTTP 404: Not Found');
    expect(said).toContain('the results of its tests could not be read: the run uploaded no artifact test-results');
    expect(said).not.toContain('failed tests');
    expect(said).not.toContain('failed jobs');
  });

  it('name the units that were not built', () => {
    const said = nightlyRedWords(nightly({ failed: [], unbuilt: [{ unit: 'soak', why: 'error[E0432]' }] }), SINCE);
    expect(said).toContain('units not built: soak');
    expect(said).not.toContain('failed tests');
  });
});

describe('the words of a nightly workflow the engine cannot say as it is', () => {
  const unknown = (reason: NightlyUnknown['reason']): NightlyUnknown => ({
    project: 'Firn-wf',
    workflow: 'nightly.yml',
    since: SINCE,
    reason,
  });

  it('say a workflow that has not run, with why and when it last ran', () => {
    const said = nightlyUnknownWords(unknown({ kind: 'notRun', why: 'it has no run on main' }));
    expect(said).toMatch(/^has not run on main as it usually does, since \d\d-\d\d \d\d:\d\d: it has no run on main$/);
    const late = nightlyUnknownWords(unknown({ kind: 'notRun', why: 'its latest run began long ago', last: SINCE }));
    expect(late).toMatch(/; its latest run began \d\d-\d\d \d\d:\d\d$/);
  });

  it('say a workflow that ran once and one GitHub could not be read for, the engine trying again only for a cause that passes', () => {
    expect(nightlyUnknownWords(unknown({ kind: 'cadenceUnknown' }))).toContain('has run once, so how often it runs is not known');
    const held = unknown({ kind: 'unreadable', why: 'HTTP 502: Bad Gateway', held: true });
    expect(nightlyUnknownWords(held)).toContain('the engine reads it again: HTTP 502: Bad Gateway');
    const refused = unknown({ kind: 'unreadable', why: 'HTTP 404: Not Found', held: false });
    expect(nightlyUnknownWords(refused)).toContain('was refused by GitHub');
    expect(nightlyUnknownWords(refused)).toContain('which waiting does not mend: HTTP 404: Not Found');
  });

  it('are red for what GitHub refused and orange for the rest', () => {
    expect(nightlyUnknownTone(unknown({ kind: 'unreadable', why: 'x', held: false }))).toBe('failed');
    expect(nightlyUnknownTone(unknown({ kind: 'unreadable', why: 'x', held: true }))).toBe('warn');
    expect(nightlyUnknownTone(unknown({ kind: 'notRun', why: 'x' }))).toBe('warn');
    expect(nightlyUnknownTone(unknown({ kind: 'cadenceUnknown' }))).toBe('warn');
  });
});

describe('the nightly workflows that failed on main, of every project', () => {
  it('are each with the project and the red since it stands for, and none where no project has one', () => {
    const second = nightly({ workflow: 'soak.yml' });
    const reds = [
      red({ project: 'Alpha', nightly: [nightly(), second] }),
      red({ project: 'Plain' }),
      red({ project: 'Zed', since: SINCE + 5, tests: [], nightly: [nightly({ commit: 'fedcba9876543210' })] }),
    ];
    expect(nightlyReds(reds).map(({ project, since, nightly: n }) => [project, since, n.workflow])).toEqual([
      ['Alpha', SINCE, 'nightly.yml'],
      ['Alpha', SINCE, 'soak.yml'],
      ['Zed', SINCE + 5, 'nightly.yml'],
    ]);
    expect(nightlyReds([red()])).toEqual([]);
    expect(nightlyReds([])).toEqual([]);
  });
});
