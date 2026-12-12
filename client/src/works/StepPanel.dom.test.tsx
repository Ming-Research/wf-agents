// @vitest-environment happy-dom
import '../dom-setup';

import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { afterEach, describe, expect, it } from 'vitest';

import type { Actor, Step } from '../works-api';
import { fixtureWork } from './fixtures';
import type { HistoryRow } from './placing';
import type { Reader } from './source';
import { StepTab } from './StepPanel';

let unmounts: (() => void)[] = [];
afterEach(() => {
  for (const u of unmounts) u();
  unmounts = [];
  document.body.innerHTML = '';
});

/// The text the Step of an act on the work shows, drawn on its own. An act's step reads nothing of the reader.
function actText(step: Step): string {
  const row = {
    key: `step-${step.at}`,
    at: step.at,
    step,
    names: [],
    divider: null,
    run: null,
    from: null,
    did: [],
  } as HistoryRow;
  const reader = {} as Reader;
  const container = document.createElement('div');
  document.body.append(container);
  const root = createRoot(container);
  unmounts.push(() => act(() => root.unmount()));
  act(() => root.render(<StepTab page={fixtureWork(42)} row={row} reader={reader} shown />));
  return container.textContent ?? '';
}

const ARCHITECT: Actor = { Architect: { project: 'PROJECT', work: 1, run: 1, call: 1 } };
const LET_ON = ' let C go on past its limit of send-backs, and its count started anew';
const PAUSED = ' paused the work. Only a note to a cell is answered, and a round under way goes on.';

describe('who let a cell go on past its limit, as the step says it', () => {
  // A let-on names the architect of a project, a session, the owner, or no one, where who did it was not kept. Fails
  // where a let-on by the architect is said as the owner's, or where a let-on with no maker is said as the owner's.
  it('names the architect of the project that let the cell on', () => {
    expect(actText({ kind: 'letGo', at: 3, time: 3000, cell: 'C', actor: ARCHITECT, why: null })).toContain(
      `The architect of PROJECT${LET_ON}`,
    );
  });

  it('names the session that let the cell on', () => {
    expect(actText({ kind: 'letGo', at: 3, time: 3000, cell: 'C', actor: { Session: 'architect' }, why: null })).toContain(
      `The session architect${LET_ON}`,
    );
  });

  it('still names the owner for the owner', () => {
    expect(actText({ kind: 'letGo', at: 3, time: 3000, cell: 'C', actor: 'Owner', why: null })).toContain(
      `The owner${LET_ON}`,
    );
  });

  it('says someone who was not kept let the cell on where who did it was not kept', () => {
    expect(actText({ kind: 'letGo', at: 3, time: 3000, cell: 'C', why: null })).toContain(
      `Someone who was not kept${LET_ON}`,
    );
  });
});

describe('who let the work on, as the step says it', () => {
  // A let-on names its maker as a pause does. Fails where a let-on by a session or the architect is said as the owner's, or
  // where a let-on with no maker is said as the owner's.
  it('names the session that let the work on', () => {
    expect(actText({ kind: 'resumed', at: 5, time: 5000, actor: { Session: 'architect' } })).toContain(
      'The session architect let the work on: its rounds begin again',
    );
  });

  it('names the architect of the project that let the work on', () => {
    expect(actText({ kind: 'resumed', at: 5, time: 5000, actor: ARCHITECT })).toContain(
      'The architect of PROJECT let the work on: its rounds begin again',
    );
  });

  it('still names the owner for the owner', () => {
    expect(actText({ kind: 'resumed', at: 5, time: 5000, actor: 'Owner' })).toContain(
      'The owner let the work on: its rounds begin again',
    );
  });

  it('says someone who was not kept let the work on where who did it was not kept', () => {
    expect(actText({ kind: 'resumed', at: 5, time: 5000 })).toContain(
      'Someone who was not kept let the work on: its rounds begin again',
    );
  });
});

describe('who paused the work, as the step says it', () => {
  // A pause by a person names the person as a let-on does. Fails where a session's or the architect's pause is said as
  // the owner's, or where a pause with no maker is said as the owner's.
  it('names the session that paused the work', () => {
    expect(
      actText({ kind: 'paused', at: 4, time: 4000, by: 'owner', why: null, actor: { Session: 'architect' } }),
    ).toContain(`The session architect${PAUSED}`);
  });

  it('names the architect of the project that paused the work', () => {
    expect(actText({ kind: 'paused', at: 4, time: 4000, by: 'owner', why: null, actor: ARCHITECT })).toContain(
      `The architect of PROJECT${PAUSED}`,
    );
  });

  it('still names the owner for the owner', () => {
    expect(actText({ kind: 'paused', at: 4, time: 4000, by: 'owner', why: null, actor: 'Owner' })).toContain(
      `The owner${PAUSED}`,
    );
  });

  it('says someone who was not kept paused the work where who did it was not kept', () => {
    expect(actText({ kind: 'paused', at: 4, time: 4000, by: 'owner', why: null })).toContain(
      `Someone who was not kept${PAUSED}`,
    );
  });
});
