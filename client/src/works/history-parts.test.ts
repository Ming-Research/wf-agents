import { describe, expect, it } from 'vitest';

import type { LotVerdict, StepsPart } from '../works-api';
import { fixtureWork } from './fixtures';
import { joinParts } from './history-parts';

/// A verdict on a lot of one work, taken at this place.
const verdict = (at: number): LotVerdict => ({
  run: at,
  at,
  time: at * 1000,
  works: [{ work: 5, share: 'passed' }],
  result: { kind: 'passed' },
  steps: 0,
});

/// A part of a history with no step, holding these verdicts.
const part = (...lots: LotVerdict[]): StepsPart => ({ steps: [], blocks: [], earlier: null, lots });

describe('the parts of a work read back are joined', () => {
  // Each part holds the verdicts whose places lie in it, the latest first; joined, the page holds each once, the latest
  // first. Fails where the verdicts of the parts before are dropped, held twice, or put before a later one.
  it('with the verdicts of each part, each once and the latest first', () => {
    const latest = { ...fixtureWork(41), lots: [verdict(90), verdict(80)] };
    const joined = joinParts(latest, [part(verdict(60), verdict(50)), part(verdict(30))]);
    expect(joined.lots?.map((lot) => lot.at)).toEqual([90, 80, 60, 50, 30]);
  });

  it('with no verdict where the engine gives none', () => {
    // The made-up page gives no verdicts, as an engine that does not give them.
    const bare = fixtureWork(41);
    expect(bare.lots).toBeUndefined();
    const before: StepsPart = { steps: [], blocks: [], earlier: null };
    expect(joinParts(bare, [before]).lots).toEqual([]);
  });
});
