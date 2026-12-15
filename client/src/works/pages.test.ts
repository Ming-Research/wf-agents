import { describe, expect, it } from 'vitest';

import type { Back, Round, RoundSession, Step, Version, Writer } from '../works-api';
import { isMessage, sessionsBegun } from './pages';

/// What a round handed in: nothing.
const handedIn: Back = { kind: 'handedIn', blocks: [] };

/// A round of a run that began at `began` and came back with what it handed in, in the session of its line where one
/// is given.
function round(number: number, session: RoundSession | null, began: number): Round {
  return {
    number,
    began,
    ended: began + 1,
    given: { kind: 'task' },
    back: handedIn,
    spent: null,
    context: null,
    compactions: 0,
    session,
    tries: [],
    missed: null,
    estimated: false,
    judged: { cost: null, time: null },
  };
}

/// A run of this cell at this place, with these rounds, finished.
function run(n: number, cell: string, at: number, rounds: Round[]): Step {
  return {
    kind: 'run',
    run: n,
    cell,
    at,
    time: at * 1000,
    because: [],
    basis: [],
    rounds,
    halts: [],
    end: { kind: 'finished', at: at + 1, time: at * 1000 + 1, writes: [] },
    spent: {
      usdMicros: 0,
      inputTokens: 0,
      cacheWrittenTokens: 0,
      unsplitTokens: 0,
      cachedTokens: 0,
      outputTokens: 0,
      workingMs: 0,
      rounds: 0,
    },
  };
}

// The made-up source gives each run the new sessions it began as the engine does (`RunPage`), whose test has the same
// cases. Fails where made-up data gives a session to another run than the engine would.
describe('the new sessions each run began, as made-up data gives them', () => {
  it('gives each new session to the run that began it: by its number on its line, or, lost or compacted, to the round then under way', () => {
    const builder = (number: number): RoundSession => ({ line: 'builder', number });
    const steps: Step[] = [
      run(1, 'plan', 1, [round(1, null, 1000)]),
      { kind: 'session', at: 2, time: 2000, line: 'builder', why: { kind: 'owner' } },
      run(2, 'implement', 3, [round(1, builder(1), 3000), round(2, builder(1), 4000)]),
      { kind: 'session', at: 5, time: 4500, line: 'builder', why: { kind: 'compacted' } },
      // A session whose first round has not begun is with no run yet.
      { kind: 'session', at: 6, time: 6000, line: 'builder', why: { kind: 'limit', context: 600_000, limit: 500_000 } },
    ];
    const begun = sessionsBegun(steps);
    expect([...begun.keys()]).toEqual([2]);
    expect(begun.get(2)?.map((s) => s.why.kind)).toEqual(['owner', 'compacted']);
  });
});

describe("a cell's words, as made-up data gives them", () => {
  it('counts a version a person wrote as a message whoever the person was, and one a cell or the outside wrote only as the cell replied', () => {
    const version = (by: Writer, over: Partial<Version> = {}): Version => ({
      at: 1,
      number: 1,
      time: 1000,
      by,
      meaning: 1,
      value: null,
      saidTo: null,
      chars: 5,
      empty: false,
      ...over,
    });
    for (const by of [{ kind: 'owner' }, { kind: 'architect', project: 'wf-agents' }, { kind: 'session', name: 'architect' }, { kind: 'unknown' }] as const) {
      expect(isMessage(version(by))).toBe(true);
      expect(isMessage(version(by, { empty: true }))).toBe(false);
    }
    expect(isMessage(version({ kind: 'outside' }))).toBe(false);
    expect(isMessage(version({ kind: 'run', run: 2, cell: 'write' }))).toBe(false);
    expect(isMessage(version({ kind: 'run', run: 2, cell: 'write' }, { reply: true }))).toBe(true);
  });
});
