import { describe, expect, it } from 'vitest';

import { cell, flowOf, outlineOf } from '../testing';
import type { HaltRow, Round, Spent, Step, WorkPage } from '../works-api';
import { usagePageOf } from './used';

const MINUTE = 60_000;

const FLOW = flowOf(
  [
    cell('plan', { watches: ['request'], outputs: ['plan'] }),
    cell('check', { kind: 'engine', line: null, task: null, act: 'check', watches: ['plan'], outputs: ['ci'] }),
  ],
  { request: { people: true }, plan: {}, ci: { values: ['green', 'red'] } },
);

const spent = (usd: number, minutes: number): Spent => ({
  usdMicros: usd * 1_000_000,
  inputTokens: 100,
  cacheWrittenTokens: 0,
  unsplitTokens: 0,
  cachedTokens: 300,
  outputTokens: 10,
  workingMs: minutes * MINUTE,
  rounds: 1,
});

/// A round of the engineer's line from this minute to that, which cost so many dollars.
function round(number: number, from: number, to: number, usd: number, over: Partial<Round> = {}): Round {
  return {
    number,
    began: from * MINUTE,
    ended: to * MINUTE,
    given: { kind: 'task' },
    back: null,
    spent: spent(usd, to - from),
    context: 400,
    compactions: 0,
    session: { line: 'engineer', number: 0 },
    tries: [{ attempt: 1, ran: { level: '2', model: 'claude-sonnet-5-5', effort: 'high' }, filled: [] }],
    missed: null,
    estimated: false,
    judged: { cost: null, time: null },
    ...over,
  };
}

function run(number: number, cellId: string, rounds: Round[], halts: HaltRow[] = []): Step {
  return {
    kind: 'run',
    run: number,
    cell: cellId,
    at: number,
    time: rounds[0].began,
    because: [],
    basis: [],
    rounds,
    halts,
    end: null,
    spent: spent(0, 0),
  };
}

/// A work whose plan ran a round, was sent back and ran another in its line's first session; whose line then began a
/// session for its context; whose plan ran again in it on another model and called a tool; and whose check ran.
function work(): WorkPage {
  const steps: Step[] = [
    run(1, 'plan', [
      round(1, 0, 10, 1),
      round(2, 20, 25, 1, { given: { kind: 'sentBack', unmet: [] }, context: 800, compactions: 1 }),
    ]),
    { kind: 'session', at: 9, time: 26 * MINUTE, line: 'engineer', why: { kind: 'limit', context: 900, limit: 500 } },
    run(
      2,
      'plan',
      [
        round(1, 30, 40, 3, {
          session: { line: 'engineer', number: 1 },
          tries: [{ attempt: 1, ran: { level: '3', model: 'claude-opus-5-5', effort: null }, filled: [] }],
        }),
      ],
      [{ halt: 4, what: { kind: 'tool', name: 'shell', input: 'npm test' }, made: 40 * MINUTE, done: 45 * MINUTE, chars: 3, time: null, size: null }],
    ),
    run(3, 'check', [round(1, 50, 52, 0, { session: null, tries: [], context: null })]),
  ];
  return { summary: {}, steps, flow: FLOW, outline: outlineOf(FLOW) } as WorkPage;
}

// The made-up source gives the Usage tab what the engine would: on the cases of the engine's own tests
// (`crates/web/src/usage/tests.rs`), the same totals, time, rows and sessions, the latest first a page at a time. Fails
// where the made-up page of usage draws a work otherwise than the engine would give it.
describe('what a made-up work used', () => {
  it("is worked out by the engine's rules", () => {
    const u = usagePageOf(work(), 0);
    expect([u.rounds, u.agentRounds, u.sentBack, u.compactions, u.start, u.end, u.underWay]).toEqual([
      4,
      3,
      1,
      1,
      0,
      52 * MINUTE,
      32 * MINUTE,
    ]);
    expect([u.spent.usdMicros, u.spent.cachedTokens]).toEqual([5_000_000, 1200]);
    expect(u.recent.time).toEqual({ model: 25 * MINUTE, tool: 5 * MINUTE, engine: 2 * MINUTE, notRunning: 20 * MINUTE });
    expect(u.recent.stretches.map((s) => `${s.kind} ${s.start / MINUTE}-${s.end / MINUTE}`)).toEqual([
      'model 0-10',
      'gap 10-20',
      'model 20-25',
      'gap 25-30',
      'model 30-40',
      'tool 40-45',
      'gap 45-50',
      'tool 50-52',
    ]);
    expect(u.models.map((m) => [m.ran?.model, m.spent.rounds, m.spent.usdMicros])).toEqual([
      ['claude-opus-5-5', 1, 3_000_000],
      ['claude-sonnet-5-5', 2, 2_000_000],
    ]);
    expect(u.cells.map((c) => [c.cell, c.rounds, c.usdMicros])).toEqual([
      ['plan', 3, 5_000_000],
      ['check', 1, 0],
    ]);
    expect(u.sessions.map((s) => [s.number, s.why, s.spent.rounds, s.context, s.compactions])).toEqual([
      [1, { kind: 'limit', context: 900, limit: 500 }, 1, 400, 0],
      [0, null, 2, 800, 1],
    ]);
    expect(u.recent.context[0].points.map((p) => [p.at, p.context, p.compacted])).toEqual([
      [0, 400, false],
      [1, 800, true],
    ]);
    expect(u.tools).toEqual([{ name: 'shell', calls: 1, ms: 5 * MINUTE }]);
    const before = usagePageOf(work(), 0, { before: 1, count: 1 });
    expect([before.sessions.map((s) => s.number), before.sessionCount, before.earlier]).toEqual([[0], 2, 0]);
  });
});
