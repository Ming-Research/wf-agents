import { describe, expect, it } from 'vitest';

import type { Step, Writer } from '../works-api';
import { recordPartOf } from './record';

describe("an item's record, as made-up data gives it", () => {
  it('holds a write of any person among what was done to the item, and no write of the outside or of a cell', () => {
    const wrote = (at: number, by: Writer): Step => ({
      kind: 'wrote',
      at,
      time: at * 1000,
      block: 'request',
      by,
      changed: true,
      value: null,
      chars: 5,
    });
    const item = { added: 0, history: { first: { title: 'Greet', level: null, dependsOn: [] }, changes: [] } };
    const entries = (by: Writer) => recordPartOf(item, [wrote(1, by)]).entries;
    // The adding is one entry; a person's write is another.
    for (const by of [{ kind: 'owner' }, { kind: 'architect', project: 'wf-agents' }, { kind: 'session', name: 'architect' }, { kind: 'unknown' }] as Writer[]) {
      expect(entries(by)).toBe(2);
    }
    expect(entries({ kind: 'outside' })).toBe(1);
    expect(entries({ kind: 'run', run: 2, cell: 'plan' })).toBe(1);
  });
});
