import { describe, expect, it } from 'vitest';

import { BAR_KINDS, type BarKind, TRACK_KINDS, TRACK_WORDS, barSpans } from './track';

/// The kinds drawn in the yellow of waiting its turn that say what they are only on pointing at them.
const YELLOW_ON_POINTING: BarKind[] = [
  'slot',
  'usage-limit',
  'offline',
  'unavailable',
  'host-limit',
  'host-fault',
  'no-runner',
];

describe("a work's time track", () => {
  it('draws a stretch nothing ran in as what the work waited for, each run of a character one block, its end bare', () => {
    const bar = `mm${'o'.repeat(4)}m${'p'.repeat(2)}t${'w'.repeat(2)}.m..`;
    const spans = barSpans(bar);
    expect(spans.map((s) => s.kind)).toEqual(['model', 'owner', 'model', 'paused', 'tool', 'items', 'gap', 'model']);
    const whole = [...bar].length;
    expect(spans[1]).toEqual({ key: '2', kind: 'owner', left: (2 / whole) * 100, width: (4 / whole) * 100 });
    // The end after the last block is bare.
    const last = spans[spans.length - 1];
    expect(last.left + last.width).toBeCloseTo(((whole - 2) / whole) * 100);
  });

  it('draws what nothing says at the start of the bar, where the work waited before its first round', () => {
    const spans = barSpans('..mm');
    expect(spans.map((s) => s.kind)).toEqual(['gap', 'model']);
    expect(spans[0]).toEqual({ key: '0', kind: 'gap', left: 0, width: 50 });
  });

  it('knows every character the engine writes, and says what each kind is on pointing at it', () => {
    expect(Object.keys(BAR_KINDS).sort()).toEqual(
      ['.', '?', 'f', 'g', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'w'].sort(),
    );
    // Every kind but a wait for a slot and the waits on the outside, which are drawn as the turn is and say what they
    // are on pointing at them, has its colour in the legend.
    expect([...TRACK_KINDS].sort()).toEqual(
      [...new Set(Object.values(BAR_KINDS))].filter((k) => !YELLOW_ON_POINTING.includes(k)).sort(),
    );
    for (const kind of Object.values(BAR_KINDS)) expect(TRACK_WORDS[kind]).toBeTruthy();
    expect(barSpans('....')).toEqual([]);
  });

  it('draws a wait for a slot as a block of its own that says so on pointing at it, and not as the stretch nothing says', () => {
    const spans = barSpans('mmsssm');
    expect(spans.map((s) => s.kind)).toEqual(['model', 'slot', 'model']);
    expect(spans[1]).toMatchObject({ left: (2 / 6) * 100, width: (3 / 6) * 100 });
    expect(TRACK_WORDS.slot).toContain('Waiting for a slot');
    expect(TRACK_WORDS.slot).not.toBe(TRACK_WORDS.gap);
    // It is no colour of the legend: it is drawn in the yellow of waiting its turn.
    expect(TRACK_KINDS).not.toContain('slot');
  });

  it('draws each wait on the outside as a block of its own that names what held the work back on pointing at it', () => {
    const waits: [string, string, string][] = [
      ['l', 'usage-limit', "the account's usage limit was reached"],
      ['n', 'offline', 'the network cannot be reached'],
      ['u', 'unavailable', "the agents' service is down, overloaded or not answering"],
      ['g', 'host-limit', "GitHub's limit on its requests"],
      ['f', 'host-fault', 'GitHub failed'],
      ['r', 'no-runner', 'no machine took the run'],
      ['b', 'behind', "GitHub's list of jobs is behind the run"],
    ];
    for (const [char, kind, why] of waits) {
      const spans = barSpans(`mm${char}${char}m`);
      expect(spans.map((s) => s.kind)).toEqual(['model', kind, 'model']);
      expect(spans[1]).toMatchObject({ left: (2 / 5) * 100, width: (2 / 5) * 100 });
      expect(TRACK_WORDS[kind as keyof typeof TRACK_WORDS]).toBe(`Waiting on the outside: ${why}`);
      // No wait on the outside has an entry of its own in the legend.
      expect(TRACK_KINDS).not.toContain(kind);
    }
    expect(new Set(waits.map(([, kind]) => TRACK_WORDS[kind as keyof typeof TRACK_WORDS])).size).toBe(waits.length);
  });

  it('draws a stretch whose wait is not known, of a work that kept no time, as a block of its own that says so', () => {
    const spans = barSpans('m??t');
    expect(spans.map((s) => s.kind)).toEqual(['model', 'unknown', 'tool']);
    expect(TRACK_WORDS.unknown).toContain('not known');
    expect(TRACK_WORDS.unknown).not.toBe(TRACK_WORDS.gap);
  });

  it("draws a wait for the project's turn to check and merge as a block of its own, saying so on pointing at it", () => {
    const spans = barSpans('mmqqqm');
    expect(spans.map((s) => s.kind)).toEqual(['model', 'turn', 'model']);
    expect(spans[1]).toMatchObject({ left: (2 / 6) * 100, width: (3 / 6) * 100 });
    expect(TRACK_WORDS.turn).toBe('Waiting for its turn to check and merge');
    for (const kind of TRACK_KINDS) if (kind !== 'turn') expect(TRACK_WORDS[kind]).not.toBe(TRACK_WORDS.turn);
  });
});
