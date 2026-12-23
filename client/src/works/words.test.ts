import { describe, expect, it } from 'vitest';

import waitsOverseerJson from '../../../crates/web/tests/waits-overseer.json?raw';
import { keyed } from '../testing';
import { actOf } from './waiting';
import type { Actor, Now, Outage, RanOn, Round, StateOf, Step, Summary, Wait, Waited, Writer } from '../works-api';
import {
  ARCHITECT_ANSWERS_WORDS,
  SETTINGS_RUNNING_WORDS,
  SPAN_WORDS,
  STATE,
  agentSentUnreadable,
  actorSaid,
  asOf,
  callState,
  callsWaited,
  causeWords,
  clock,
  copiesFailedWords,
  mergesFirstWords,
  costWords,
  dollars,
  duration,
  givenAgain,
  isOpen,
  isWayRound,
  itemName,
  itemsWords,
  latelyFigure,
  latelyWords,
  listedState,
  nowTone,
  nowWords,
  outageWords,
  plain,
  ranLast,
  readAgainWords,
  runTook,
  sentence,
  sessionWords,
  spentDollars,
  spentKeys,
  systemReadFailedWords,
  stateOf,
  stateParts,
  stateSaid,
  stateWords,
  steppedPieces,
  stoppedAt,
  tokens,
  toolFileUnreadable,
  spentWords,
  tokensWords,
  unreadCount,
  waitCount,
  waitCounted,
  waitedWords,
  waitsItsTurn,
  workName,
  writerSign,
  writerWords,
} from './words';

const precondition: Waited = {
  kind: 'precondition',
  test: 'approved',
  words: 'The owner approved the merge',
  by: [{ kind: 'owner' }],
};
const sentBackTwice: Waited = {
  kind: 'halt',
  halt: 4,
  who: 'owner',
  what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } },
};
const question: Waited = {
  kind: 'halt',
  halt: 4,
  who: 'owner',
  what: { kind: 'question', who: 'owner', question: 'Show the cached tokens apart?' },
};

/// A work of item #4 doing this now, waiting on the owner for these, as the engine's list says.
const doing = (now: Now, waits: Wait[] = []): Pick<Summary, 'item' | 'state' | 'now' | 'cells' | 'waits'> =>
  keyed({ item: 4, now, cells: [], waits });

const limit: Wait = {
  key: 'limit',
  why: '`review` sent the cell back, 3 in a row, which is its limit.',
  ends: { kind: 'letGo', cell: 'merge' },
};

describe('the Architects answer switch, in words', () => {
  it('says what architects can answer with the switch on and off', () => {
    expect(ARCHITECT_ANSWERS_WORDS.onTitle).toContain('answers ordinary questions');
    expect(ARCHITECT_ANSWERS_WORDS.onTitle).toContain('any option');
    expect(ARCHITECT_ANSWERS_WORDS.onTitle).toContain('hold before a merge');
    expect(ARCHITECT_ANSWERS_WORDS.offTitle).toContain('can still answer how to split the work');
  });
});

describe('who wrote a version, in words', () => {
  it("names a person's version by who the engine kept for it, and the owner only where the owner wrote it", () => {
    expect(writerWords({ kind: 'owner' })).toBe('the owner');
    expect(writerWords({ kind: 'architect', project: 'wf-agents' })).toBe('the architect of wf-agents');
    expect(writerWords({ kind: 'session', name: 'architect' })).toBe('the session architect');
    expect(writerWords({ kind: 'unknown' })).toBe('someone who was not kept');
    expect(writerWords({ kind: 'outside' })).toBe('the outside');
    expect(writerWords({ kind: 'run', run: 3, cell: 'plan' })).toBe('plan');
  });

  it('marks every person with the people sign, the outside with its own, and a cell with none', () => {
    const people: Writer[] = [
      { kind: 'owner' },
      { kind: 'architect', project: 'wf-agents' },
      { kind: 'session', name: 'architect' },
      { kind: 'unknown' },
    ];
    expect(people.map(writerSign)).toEqual(['people', 'people', 'people', 'people']);
    expect(writerSign({ kind: 'outside' })).toBe('outside');
    expect(writerSign({ kind: 'run', run: 3, cell: 'plan' })).toBeNull();
  });

  it("says a person's write in the item's record of changes whoever the person was, and says nothing of the outside's or a cell's", () => {
    const wrote = (by: Writer): Step => ({
      kind: 'wrote',
      at: 4,
      time: 4000,
      block: 'request',
      by,
      changed: true,
      value: null,
      chars: 5,
    });
    for (const by of [{ kind: 'owner' }, { kind: 'architect', project: 'wf-agents' }, { kind: 'session', name: 'assistant' }, { kind: 'unknown' }] as Writer[]) {
      expect(steppedPieces(wrote(by))).toEqual(['Wrote ', { name: 'request' }]);
    }
    expect(steppedPieces(wrote({ kind: 'outside' }))).toBeNull();
    expect(steppedPieces(wrote({ kind: 'run', run: 3, cell: 'plan' }))).toBeNull();
  });
});

describe('who did a thing, in words', () => {
  it('uses the same words for the owner, a session, an architect and someone not kept', () => {
    expect(actorSaid('Owner')).toBe('the owner');
    expect(actorSaid({ Session: 'reviewer' })).toBe('the session reviewer');
    expect(actorSaid({ Architect: { project: 'wf-agents', work: 1, run: 1, call: 1 } })).toBe(
      'the architect of wf-agents',
    );
    expect(actorSaid(null)).toBe('someone who was not kept');
  });
});

describe('when what a view shows was read', () => {
  // Fails where a reading of another day reads as one of today, as its minute alone would.
  it('says the minute of a reading of the day it is now, and the day too of one of another day, in the browser\'s time zone', () => {
    const at = new Date(2026, 10, 9, 14, 32, 10).getTime();
    expect(asOf(at, new Date(2026, 10, 9, 23, 59).getTime())).toBe('as of 14:32');
    expect(asOf(at, new Date(2026, 10, 10, 0, 1).getTime())).toBe('as of 11-09 14:32');
    // The same day of the year a year on is another day.
    expect(asOf(at, new Date(2027, 10, 9, 15, 0).getTime())).toBe('as of 11-09 14:32');
  });
});

describe("a work's number and an item's, as the engine writes them", () => {
  it('writes a work as W and its number, an item as # and its number, and a holder of the turn as a work', () => {
    expect(workName(43)).toBe('W43');
    expect(itemName(79)).toBe('#79');
    const turn: Waited = { kind: 'turn', holder: 7, lot: [7], since: 0 };
    expect(waitedWords(turn)).toContain('W7');
  });

  it('says that the holder of the turn merges first, and until when the work that does merges first', () => {
    const turn: Waited = { kind: 'turn', holder: 7, lot: [7], since: 0, first: true };
    expect(waitedWords(turn)).toBe('W7, which merges first, to merge');
    const until = new Date(2027, 10, 9, 15, 30).getTime();
    expect(mergesFirstWords(until)).toBe('Merges first (until 11-09 15:30 at latest)');
  });
});

describe('what a work does now, in words', () => {
  it('names every state by the one catalogue: the word first, then the cell, then why', () => {
    const since = Date.UTC(2026, 10, 9, 14, 2);
    expect(nowWords(doing({ kind: 'fault', words: 'Two entries at place 3' }))).toBe('Stuck · Two entries at place 3');
    expect(nowWords(doing({ kind: 'merged', time: 5000 }))).toBe('Merged');
    expect(nowWords(doing({ kind: 'cancelled', time: 5000 }))).toBe('Cancelled');
    // A state the engine could not work out is said as broken, with the engine's words, not as a halt.
    expect(nowWords(doing({ kind: 'broken', words: 'the driver names no turn' }))).toBe(
      'Broken · the driver names no turn',
    );
    // What waits on the owner is still said first, and the broken state is not hidden by it.
    expect(nowWords(doing({ kind: 'broken', words: 'the driver names no turn' }, [limit]))).toBe(
      'Waiting · review sent the cell back, 3 in a row, which is its limit. Waiting for the owner. the driver names no turn',
    );
    expect(nowWords(doing({ kind: 'round', cell: 'implement', run: 5, round: 2, since }))).toBe('Running · implement');
    // A paused or held work names the cell it would go on at, as the engine names it.
    expect(nowWords(doing({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }))).toBe(
      'Paused by someone who was not kept · plan',
    );
    // A stall is said as the engine says it, its names bare on the line.
    const stall = 'Nothing new runs this last cell, and no cell can write what runs it.';
    expect(nowWords(doing({ kind: 'stalled', at: 'M2', on: [], by: [], why: stall }))).toBe(
      'Stuck · M2 · Nothing new runs this last cell, and no cell can write what runs it.',
    );
    // Each of the engine's reasons is followed by who can end that wait. The cell is named once.
    const pause: Wait = {
      key: 'pause',
      why: 'The engine paused the work. The agent could not start',
      ends: { kind: 'resume' },
    };
    const engine = doing({ kind: 'paused', ran: true, at: 'plan', by: 'engine', why: 'The agent could not start' }, [pause]);
    expect(nowWords(engine)).toBe(
      'Waiting · plan · The engine paused the work. The agent could not start. Waiting for the owner.',
    );
    // The cell is said once, in its place: the reason beside it does not name it.
    const atLimit = nowWords(doing({ kind: 'waits', at: 'merge', on: [precondition, { kind: 'limit', runs: 3, by: 'review' }] }, [limit]));
    expect(atLimit).toBe('Waiting · merge · review sent the cell back, 3 in a row, which is its limit. Waiting for the owner.');
    expect(atLimit.split('merge').length).toBe(2);
    // Two reasons are two sentences, a name in backticks said bare on the line.
    const ruling: Wait = {
      key: 'write-verdict',
      why: '`verdict` keeps `verdict = yes` from holding.',
      ends: { kind: 'write', block: 'verdict', value: 'yes' },
    };
    const sentBackLimit: Wait = {
      key: 'limit',
      why: "The cell's run had 2 returns sent back, which is its limit.",
      ends: { kind: 'goOn', halt: 4 },
    };
    expect(
      nowWords(doing({ kind: 'waits', at: 'merge', on: [precondition, sentBackTwice] }, [sentBackLimit, ruling, pause])),
    ).toBe(
      "Waiting · merge · The cell's run had 2 returns sent back, which is its limit. Waiting for the owner. " +
        'verdict keeps verdict = yes from holding. Waiting for the owner. ' +
        'The engine paused the work. The agent could not start. Waiting for the owner.',
    );
    // A question the merge waits for is said by what it asks, each once.
    const merge = (name: string, ask: string): Wait => ({
      key: `answer-${name}`,
      why: ask,
      ends: { kind: 'answer', question: name, version: 4 },
    });
    const both = [merge('scope', '选哪一种？'), merge('keep', 'Keep the old table?')];
    expect(nowWords(doing({ kind: 'waits', at: 'M1', on: [precondition] }, both))).toBe(
      'Waiting · M1 · 选哪一种？ Waiting for the owner. Keep the old table? Waiting for the owner.',
    );
    // What waits for another names who gives it.
    expect(nowWords(doing({ kind: 'waits', at: 'plan', on: [{ kind: 'slot' }] }))).toBe(
      'Waiting for the engine · plan · a free slot, which the engine gives in its order',
    );
    expect(nowWords(doing({ kind: 'waits', at: 'M2', on: [{ kind: 'turn', holder: 12, lot: [12], since }] }))).toBe(
      "Waiting for W12 · M2 · the project's turn to check and merge, which W12 has",
    );
    // The turn a lot holds names every work of it, in the order their commits are made.
    expect(nowWords(doing({ kind: 'waits', at: 'M2', on: [{ kind: 'turn', holder: 12, lot: [12, 9, 15], since }] }))).toBe(
      "Waiting for W12, W9, W15 · M2 · the project's turn to check and merge, which W12, W9, W15 have together",
    );
    expect(nowWords(doing({ kind: 'next', cell: 'plan' }))).toBe('Running · plan');
  });

  // A work at its last cell that nothing new runs waits for no one: the engine says it is idle, and every view says
  // Idle, in the quiet tone, at its cell, with no reason after it. Fails where it is said to wait for those who write
  // what runs the cell, or to wait its turn.
  it('says Idle of a work at its last cell that nothing new runs, with its cell and nothing after it', () => {
    const idle = doing({
      kind: 'waits',
      at: 'K1',
      on: [
        { kind: 'new', block: 'talks', by: [{ kind: 'outside', source: 'talks' }] },
        { kind: 'new', block: 'policy', by: [{ kind: 'cell', cell: 'P2' }] },
      ],
    });
    expect(idle.state).toBe('idle');
    expect(STATE.idle).toBe('Idle');
    expect(stateOf(idle)).toEqual({ tone: 'quiet', word: STATE.idle, which: 'idle', cell: 'K1' });
    expect(stateWords(idle)).toBe('Idle · K1');
    expect(nowWords(idle)).toBe('Idle · K1');
    expect(listedState(idle)).toBe('idle');
    expect(waitsItsTurn(idle)).toBe(false);
  });

  // A precondition that several cells can make hold is made by any one of them: the state names them with "or", as the
  // wait's own words do. Fails where the state says "and", which reads as though every one of them were needed.
  it('names the cells that can make a precondition hold with "or", as the wait says them', () => {
    const either: Waited = {
      kind: 'precondition',
      test: 'ready',
      words: 'The plan is ready',
      by: [
        { kind: 'cell', cell: 'R1' },
        { kind: 'cell', cell: 'R2' },
      ],
    };
    const waiting = doing({ kind: 'waits', at: 'M1', on: [either] });
    expect(waiting.state).toBe('waiting');
    expect(stateOf(waiting)).toEqual({ tone: 'quiet', word: 'Waiting for R1 or R2', which: 'waiting', cell: 'M1' });
    expect(waitedWords(either)).toBe('The plan is ready, which cell R1 or cell R2 can make hold');
    expect(nowWords(waiting)).toBe('Waiting for R1 or R2 · M1 · The plan is ready, which cell R1 or cell R2 can make hold');
  });

  it('says the wait of a cell whose last returns each left the same versions undealt with, by the blocks and how many times', () => {
    const left: Waited = { kind: 'left', runs: 3, blocks: ['owner_waits', 'happened'] };
    expect(waitedWords(left)).toBe(
      'the owner to let the cell go on: its last 3 returns in a row each asked for no call and left owner_waits, happened undealt with at the same version',
    );
  });

  it('names the cell a work is stopped at, for the owner or by the engine, and none while it is not so stopped', () => {
    expect(stoppedAt(doing({ kind: 'waits', at: 'merge', on: [precondition] }, [limit]))).toBe('merge');
    expect(stoppedAt(doing({ kind: 'stalled', at: 'I1', on: [], by: [], why: 'x' }))).toBe('I1');
    const open = { cell: 'I1', state: 'resting' as const, finished: 1, record: 7, open: 9 };
    expect(stoppedAt(keyed({ now: { kind: 'fault', words: 'x' }, cells: [open], waits: [] }))).toBe('I1');
    expect(stoppedAt(doing({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }))).toBeNull();
    expect(stoppedAt(doing({ kind: 'next', cell: 'plan' }))).toBeNull();
  });

  it('says the state word of the catalogue, and the cell only where the state names one', () => {
    expect(stateOf(doing({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }))).toEqual({
      tone: 'quiet',
      word: 'Paused by someone who was not kept',
      which: 'paused',
      cell: 'plan',
    });
    expect(
      stateOf({
        ...doing({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }),
        pausedBy: { Session: 'reviewer' },
      }).word,
    ).toBe('Paused by the session reviewer');
    expect(stateOf(doing({ kind: 'fault', words: 'x' }))).toEqual({
      tone: 'failed',
      word: STATE.stuck,
      which: 'stuck',
      cell: null,
    });
    expect(stateOf(doing({ kind: 'broken', words: 'x' }))).toEqual({
      tone: 'failed',
      word: STATE.broken,
      which: 'broken',
      cell: null,
    });
    expect(STATE.broken).not.toBe(STATE.stuck);
    // A work that waits for the calls of tools the engine carries out is neither running nor done: it waits for each
    // tool by its name, where it runs, in the yellow of a call.
    const tool: Waited = { kind: 'halt', halt: 2, who: null, what: { kind: 'tool', name: 'ci', input: 'all' } };
    const calling = keyed({ now: { kind: 'waits', at: 'M1', on: [tool] } as Now, cells: [{ cell: 'M1', state: 'calling' as const, finished: 0, record: null, open: 1 }], waits: [] });
    expect(stateOf(calling)).toEqual({
      tone: 'calling',
      word: 'Waiting for ci by the engine',
      which: 'calling',
      cell: 'M1',
    });
    // The act of an engine cell under way, its cell marked as calling, is waited for as a call, by where it runs.
    const act = keyed({ ...calling, now: { kind: 'round', cell: 'M1', run: 3, round: 1, since: 5, at: 'https://ci/9' } as Now });
    expect(stateOf(act)).toEqual({ tone: 'calling', word: 'Waiting for CI', which: 'calling', cell: 'M1' });
    expect(callsWaited(act)).toEqual([{ tool: null, ci: 'https://ci/9', queued: null, machine: null, made: 5 }]);
    expect(stateOf(keyed({ ...act, now: { kind: 'round', cell: 'M1', run: 3, round: 1, since: 5 } }))).toEqual({
      tone: 'calling',
      word: 'Waiting for the engine',
      which: 'calling',
      cell: 'M1',
    });
    // An agent's round under way runs: its cell is marked as running.
    const agent = keyed({ ...act, cells: [{ cell: 'M1', state: 'running' as const, finished: 0, record: null, open: 1 }] });
    expect(stateOf(agent)).toEqual({ tone: 'running', word: STATE.running, which: 'running', cell: 'M1' });
    expect(stateOf(doing({ kind: 'waits', at: 'merge', on: [precondition] }, [limit]))).toEqual({
      tone: 'owner',
      word: STATE.owner,
      which: 'owner',
      cell: 'merge',
    });
  });

  // The page takes the state from the key the engine gives and works none out from what the work does: a key that none
  // of what the work does would give is the state it is shown in, in the key's tone and word, at the cell the work
  // stands at. Fails where the page works the state out itself.
  it("says the state the engine's key names, whatever the work does now", () => {
    const at = (state: StateOf, now: Now) => stateOf({ state, now, cells: [], waits: [] });
    expect(at('stuck', { kind: 'next', cell: 'plan' })).toEqual({
      tone: 'failed',
      word: STATE.stuck,
      which: 'stuck',
      cell: 'plan',
    });
    expect(at('running', { kind: 'merged', time: 5000 })).toEqual({
      tone: 'running',
      word: STATE.running,
      which: 'running',
      cell: null,
    });
    expect(at('owner', { kind: 'cancelled', time: 5000 }).which).toBe('owner');
    expect(at('notStarted', { kind: 'next', cell: 'plan' }).word).toBe(STATE.notStarted);
    expect(at('items', { kind: 'next', cell: 'plan' }).word).toBe(STATE.items);
    expect(at('idle', { kind: 'next', cell: 'plan' }).word).toBe(STATE.idle);
  });

  // Reference: decisions a-hold-is-kept-on-its-item-and-inherited-when-all-dependents-are-on-hold,
  // a-works-state-says-its-items-hold-first and the-running-scope-is-the-owners: a work whose item is on hold is said so,
  // in the tone of a hold, at the cell it would begin its next round at, before what else it waits for, and where the hold
  // is another item's, with that item; one outside the running scope is out of scope, in the quiet tone. Fails where
  // either is said as a pause, names no cell, a hold of another item is said as the item's own, or the items the work
  // still waits for are left out.
  it("says On hold of a work its item's hold keeps back and Out of scope of one outside the running scope", () => {
    const held = (from: number, on: Waited[] = []): Now => ({
      kind: 'onHold',
      ran: true,
      at: 'plan',
      hold: { from, reason: 'After the release.', time: 0 },
      on,
    });
    expect(stateOf(doing(held(4)))).toEqual({ tone: 'onHold', word: 'On hold', which: 'onHold', cell: 'plan' });
    expect(stateWords(doing(held(4)))).toBe('On hold · plan');
    expect(stateParts({ ...doing(held(4)), paused: null })).toEqual(['On hold']);
    // Of another item's hold, the item is named, a link in a line that can hold one.
    expect(stateWords(doing(held(357)))).toBe('On hold with #357 · plan');
    expect(stateParts({ ...doing(held(357)), paused: null })).toEqual(['On hold with ', { item: 357 }]);
    // What else it waits for follows the state, as a wait says it.
    const waiting = held(4, [{ kind: 'items', items: [1440] }]);
    expect(nowWords(doing(waiting))).toBe(`On hold · plan · ${waitedWords({ kind: 'items', items: [1440] })}`);
    expect(stateOf(doing({ kind: 'outOfScope', ran: false, at: 'plan' }))).toEqual({
      tone: 'quiet',
      word: 'Out of scope',
      which: 'outOfScope',
      cell: 'plan',
    });
  });

  // A paused work that has run no round is not started: that is its state, which the page reads from the engine and
  // does not work out from what else is shown.
  it('says Not started of a pause no round of the work has begun, and Paused of one after a round', () => {
    const owner = (ran: boolean) => doing({ kind: 'paused', ran, at: 'plan', by: 'owner', why: null });
    expect(stateOf(owner(false))).toEqual({ tone: 'quiet', word: STATE.notStarted, which: 'notStarted', cell: 'plan' });
    expect(stateOf(owner(true))).toEqual({
      tone: 'quiet',
      word: 'Paused by someone who was not kept',
      which: 'paused',
      cell: 'plan',
    });
    expect(stateWords(owner(false))).toBe('Not started · plan');
    expect(STATE.notStarted).not.toBe(STATE.paused);
  });

  // A person's pause that holds a work whose state says something else is said beside the state, in the work's title,
  // with who made it as the record kept it, or as someone who was not kept. The states Paused and the engine's pause
  // name themselves, and a work that has ended is held by no pause. Fails where a state hides the pause, names no one
  // where none was kept, or names a pause that does not hold.
  it("says beside a state that is not Paused who paused the work, as the record kept it, and for no work that has ended", () => {
    const round: Now = { kind: 'round', cell: 'implement', run: 1, round: 1, since: 0 };
    const held = (now: Now, paused: 'owner' | 'engine' | null, by?: Actor | null) =>
      stateParts({ ...keyed({ now, cells: [], waits: [] }), paused, pausedBy: by });
    const reviewer: Actor = { Session: 'reviewer' };
    expect(held(round, 'owner', reviewer)).toEqual(['Running', ' · ', 'Paused by the session reviewer']);
    expect(held(round, 'owner', null)).toEqual(['Running', ' · ', 'Paused by someone who was not kept']);
    expect(held(round, 'owner')).toEqual(['Running', ' · ', 'Paused by someone who was not kept']);
    const never: Now = { kind: 'paused', ran: false, at: 'plan', by: 'owner', why: null };
    expect(held(never, 'owner', { Architect: { project: 'wf-agents', work: 1, run: 2, call: 3 } })).toEqual([
      'Not started',
      ' · ',
      'Paused by the architect of wf-agents',
    ]);
    const after: Now = { ...never, ran: true };
    expect(held(after, 'owner', reviewer)).toEqual(['Paused by the session reviewer']);
    expect(held(round, 'engine', reviewer)).toEqual(['Running']);
    expect(held(round, null)).toEqual(['Running']);
    expect(held({ kind: 'merged', time: 5000 }, 'owner', reviewer)).toEqual(['Merged']);
    expect(held({ kind: 'cancelled', time: 5000 }, 'owner', reviewer)).toEqual(['Cancelled']);
  });

  it('says when a round to be given again is given: once what holds it back is lifted, where something does', () => {
    expect(givenAgain({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null })).toBe(
      'to be given once the pause is lifted',
    );
    expect(givenAgain({ kind: 'onHold', ran: true, at: 'plan', hold: { from: 1, reason: 'After the release.', time: 0 }, on: [] })).toBe(
      'to be given once the hold is lifted',
    );
    expect(givenAgain({ kind: 'outOfScope', ran: true, at: 'plan' })).toBe('to be given once its item is in the running scope');
    expect(givenAgain({ kind: 'next', cell: 'plan' })).toBe('to be given again');
  });

  it('says on a card what the engine says of its state, and that a round held by a pause is given once it is lifted', () => {
    const failed = [{ cell: 'plan', state: 'failed' as const, finished: 0, record: null, open: 1 }];
    const resting = [{ cell: 'plan', state: 'resting' as const, finished: 0, record: null, open: 1 }];
    const held = { kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null } as const;
    expect(stateSaid(keyed({ now: held, cells: failed, waits: [] }))).toBe(
      'Paused by someone who was not kept · plan · its last round is to be given once the pause is lifted',
    );
    expect(stateSaid(keyed({ now: held, cells: resting, waits: [] }))).toBe('Paused by someone who was not kept · plan');
    expect(stateSaid(keyed({ now: { kind: 'next', cell: 'plan' }, cells: failed, waits: [] }))).toBe('Running · plan');
    // Pause and wait are told apart by these words, though they share a colour.
    const waiting: Now = { kind: 'waits', at: 'plan', on: [{ kind: 'items', items: [3] }] };
    expect(stateSaid(keyed({ now: waiting, cells: resting, waits: [] }))).toBe(`${STATE.items} · plan`);
  });

  it('says the runner a call or an act waits for while its CI run, or the jobs of it, wait for one', () => {
    const calling = (now: Now) =>
      keyed({
        now,
        cells: [{ cell: 'M1', state: 'calling' as const, finished: 0, record: null, open: 1 }],
        waits: [],
      });
    const tool: Waited = {
      kind: 'halt',
      halt: 2,
      who: null,
      what: { kind: 'tool', name: 'run_tests', input: 'a' },
      at: 'https://ci/9',
      queuedFor: '14900k',
    };
    expect(stateOf(calling({ kind: 'waits', at: 'M1', on: [tool] })).word).toBe(
      'Waiting for run_tests in CI (queued for 14900k)',
    );
    // Once a runner took it, or where the engine says none, the words are the plain ones.
    expect(stateOf(calling({ kind: 'waits', at: 'M1', on: [{ ...tool, queuedFor: null }] })).word).toBe(
      'Waiting for run_tests in CI',
    );
    expect(stateOf(calling({ kind: 'waits', at: 'M1', on: [{ ...tool, queuedFor: undefined }] })).word).toBe(
      'Waiting for run_tests in CI',
    );
    const act: Now = { kind: 'round', cell: 'M1', run: 3, round: 1, since: 5, at: 'https://ci/9', queuedFor: '14900k' };
    expect(stateOf(calling(act)).word).toBe('Waiting for CI (queued for 14900k)');
  });

  it('says the machine a measurement waits for its turn on and how long it has waited, which the state words keep current', () => {
    const since = 1_700_000_000_000;
    const work = keyed({
      now: {
        kind: 'waits',
        at: 'I1',
        on: [
          {
            kind: 'halt',
            halt: 2,
            who: null,
            what: { kind: 'tool', name: 'run_tests', input: '{}' },
            made: since - 60_000,
            machine: { machine: '14900k', since, behind: 33 },
          },
        ],
      } as Now,
      cells: [{ cell: 'I1', state: 'calling' as const, finished: 0, record: null, open: 1 }],
      waits: [],
    });
    expect(callsWaited(work)).toEqual([
      {
        tool: 'run_tests',
        ci: null,
        queued: null,
        machine: { name: '14900k', since, behind: 33 },
        made: since - 60_000,
      },
    ]);
    const twelve = since + 12 * 60_000 + 5_000;
    expect(stateOf(work, twelve).word).toBe(
      'Waiting for run_tests by the engine (waiting 12m 5s for its turn on 14900k, behind W33)',
    );
    expect(stateWords(work, twelve)).toBe(
      'Waiting for run_tests by the engine (waiting 12m 5s for its turn on 14900k, behind W33) · 13m 5s · I1',
    );
    // Once its turn came and its run is asked for, it waits for the run, and the machine is no longer said.
    const call: Waited = {
      kind: 'halt',
      halt: 2,
      who: null,
      what: { kind: 'tool', name: 'run_tests', input: '{}' },
      at: 'https://ci/9',
      machine: null,
    };
    const running = keyed({ ...work, now: { kind: 'waits', at: 'I1', on: [call] } as Now });
    expect(stateOf(running, twelve).word).toBe('Waiting for run_tests in CI');
  });

  it('says a tool call the host could not carry out for now as the engine\'s wait before it is asked for again, with why', () => {
    const until = 1_700_000_000_000;
    const held = (obstacle: 'limit' | 'fault' | 'noRunner' | 'network', failed = 1): Waited => ({
      kind: 'halt',
      halt: 2,
      who: null,
      what: { kind: 'tool', name: 'run_tests', input: '' },
      held: { until, failed, obstacle },
    });
    const wait = `the engine's wait until ${clock(until)}, before the tool run_tests is asked for again: `;
    expect(waitedWords(held('limit'))).toBe(`${wait}GitHub's limit on its requests (1 in a row)`);
    expect(waitedWords(held('fault', 2))).toBe(`${wait}GitHub failed (2 in a row)`);
    expect(waitedWords(held('noRunner'))).toBe(`${wait}no machine took the run (1 in a row)`);
    expect(waitedWords(held('network'))).toBe(`${wait}the network failed (1 in a row)`);
    // A call not held is said as it was.
    const plain: Waited = { kind: 'halt', halt: 2, who: null, what: { kind: 'tool', name: 'run_tests', input: '' } };
    expect(waitedWords(plain)).toBe('the result of the tool run_tests');
  });

  it('says each kind of thing a work waits for, each work by its number as W12', () => {
    const tool: Waited = { kind: 'halt', halt: 2, who: null, what: { kind: 'tool', name: 'shell', input: 'ls' } };
    const returns: Waited = { kind: 'halt', halt: 3, who: 'owner', what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } } };
    const dependencies: Waited = { kind: 'items', items: [5, 7] };
    const settled: Waited = {
      kind: 'precondition',
      test: 'settled',
      words: 'No cell that judged the work says it is not settled',
      by: [{ kind: 'owner' }, { kind: 'cell', cell: 'T1' }],
    };
    expect(waitedWords(question)).toBe("the owner's answer to a question");
    expect(waitedWords(tool)).toBe('the result of the tool shell');
    expect(waitedWords(returns)).toBe('the owner to let the run go on: it reached its limit, 2 returns sent back');
    // A cell at its limit of send-backs names the cell that sent it back; one send is said once, not "1 times".
    expect(waitedWords({ kind: 'limit', runs: 3, by: 'T2' })).toBe('the owner to let the cell go on: T2 sent it back 3 times in a row');
    expect(waitedWords({ kind: 'limit', runs: 1, by: 'T2' })).toBe('the owner to let the cell go on: T2 sent it back once');
    expect(waitedWords(precondition)).toBe('The owner approved the merge, which the owner can make hold');
    expect(waitedWords(dependencies)).toBe('#5 and #7');
    expect(waitedWords(settled)).toBe(
      'No cell that judged the work says it is not settled, which the owner or cell T1 can make hold',
    );
    expect(nowTone(doing({ kind: 'waits', at: 'plan', on: [dependencies] }))).toBe('quiet');
    // A work that waits for the items it depends on has one word for it, the bar's too, and its line names them once.
    expect(stateOf(doing({ kind: 'waits', at: 'S1', on: [dependencies] })).word).toBe(STATE.items);
    expect(STATE.items).toBe('Waiting for the items it depends on');
    expect(nowWords(doing({ kind: 'waits', at: 'S1', on: [dependencies] }))).toBe(
      'Waiting for the items it depends on · S1 · #5 and #7',
    );
    expect(itemsWords([5])).toBe('#5');
    expect(itemsWords([5, 6, 7])).toBe('#5, #6 and #7');
    const main: Waited = { kind: 'outside', source: 'main', cell: 'M1', why: 'What fails also fails on main.' };
    expect(waitedWords(main)).toBe('main to move, before M1 runs again: What fails also fails on main.');
    expect(stateOf(doing({ kind: 'waits', at: 'M1', on: [main] })).word).toBe('Waiting for main');
    // At its last cell nothing new runs, a new version of a block is what a work waits for, by whom can write it.
    const fresh: Waited = { kind: 'new', block: 'words', by: [{ kind: 'owner' }, { kind: 'cell', cell: 'T1' }] };
    expect(waitedWords(fresh)).toBe('a new version of words, which the owner or cell T1 can write');
    const outside: Waited = { kind: 'new', block: 'dependencies', by: [{ kind: 'outside', source: 'dependencies' }] };
    expect(waitedWords(outside)).toBe(
      'a new version of dependencies, which the outside (dependencies) can write',
    );
    // A work that has not begun waits for the first version of what runs its first cell, by whom can write it.
    const first: Waited = { kind: 'first', block: 'background', by: [{ kind: 'owner' }] };
    expect(waitedWords(first)).toBe('the first version of background, which the owner can write');
    // A cell that gathers waits for the engine, which runs it at a time, or at once at a count of new versions.
    const gathering: Waited = {
      kind: 'gathering',
      until: new Date(2026, 11, 10, 14, 32).getTime(),
      gathered: 3,
      versions: 20,
      data: ['happened', 'architects'],
    };
    expect(waitedWords(gathering)).toBe(
      'the engine to run it at 12-10 14:32, or once 20 versions of happened, architects are new (3 now)',
    );
    expect(stateOf(doing({ kind: 'waits', at: 'K1', on: [gathering] })).word).toBe('Waiting for the engine');
  });

  it('gives what waits on the owner and a stuck work the one red tone of a stop, and the owner\'s pause a quiet one', () => {
    const pause = { key: 'pause', why: 'x', ends: { kind: 'resume' as const } };
    expect(nowTone(doing({ kind: 'paused', ran: true, at: 'plan', by: 'engine', why: 'x' }, [pause]))).toBe(
      'owner',
    );
    expect(nowTone(doing({ kind: 'fault', words: 'Two entries at place 3' }))).toBe('failed');
    expect(nowTone(doing({ kind: 'broken', words: 'x' }))).toBe('failed');
    expect(nowTone(doing({ kind: 'stalled', at: 'M2', on: [], by: [], why: 'x' }))).toBe('failed');
    expect(nowTone(doing({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }))).toBe('quiet');
  });

  it('says a work that waits for the calls of tools by each tool and where it runs, and how long it has waited, the same wherever its state is said', () => {
    const made = Date.UTC(2026, 10, 9, 14, 2);
    const ci: Waited = {
      kind: 'halt',
      halt: 7,
      who: null,
      what: { kind: 'tool', name: 'run_tests', input: '' },
      made,
      at: 'https://github.com/o/r/actions/runs/1',
    };
    const engine: Waited = { kind: 'halt', halt: 8, who: null, what: { kind: 'tool', name: 'push', input: '' } };
    const work = doing({ kind: 'waits', at: 'I1', on: [ci] });
    expect(nowTone(work)).toBe('calling');
    expect(stateWords(work, made + 252_000)).toBe('Waiting for run_tests in CI · 4m 12s · I1');
    // The calls are said by the state's words alone, never again as what it waits for.
    expect(nowWords(work, made + 252_000)).toBe('Waiting for run_tests in CI · 4m 12s · I1');
    // A call the engine does not say when it made has no time waited, and one it runs itself is said so.
    expect(stateWords(doing({ kind: 'waits', at: 'I1', on: [engine] }))).toBe('Waiting for push by the engine · I1');
    expect(stateOf(doing({ kind: 'waits', at: 'I1', on: [ci, engine] })).word).toBe(
      'Waiting for run_tests in CI and push by the engine',
    );
  });

  it('says the one count one way', () => {
    expect(waitCount(1)).toBe('1 thing waits for the owner');
    expect(waitCount(3)).toBe('3 things wait for the owner');
  });

  it('says the wait every work shares in two sentences where no check found it down, the error of the round that met it not among them', () => {
    const said = outageWords({
      service: 'agents',
      failure: 'cannotRun',
      why: 'Not logged in',
      work: 12,
      run: 3,
      round: 1,
      since: 0,
      checked: null,
      until: { kind: 'checked', at: 0 },
      holds: true,
      mayMove: false,
      unchecked: false,
    });
    expect(said).toMatch(
      /^The agents' command line cannot run since \d\d-\d\d \d\d:\d\d\. No agent's round begins until it runs again\.$/,
    );
    expect(said).not.toContain('W12');
    expect(said).not.toContain('Not logged in');
    expect(said).not.toContain('install');
  });

  it("names the account a wait's cause was found under: the check's where it found the cause said, the round's else", () => {
    const wait: Outage = {
      service: 'agents',
      failure: 'cannotRun',
      why: 'Not logged in',
      work: 12,
      run: 3,
      round: 1,
      since: 0,
      checked: null,
      until: { kind: 'checked', at: 0 },
      holds: true,
      mayMove: false,
      unchecked: false,
      account: 'first',
    };
    const found = (failure: 'cannotRun' | 'usageLimit'): Outage => ({
      ...wait,
      checked: { at: 0, taken: 1, found: { kind: 'down', failure, why: 'refused' }, account: 'second' },
    });
    expect(outageWords(wait)).toMatch(/^The agents' command line cannot run \(met under account first\) since /);
    expect(outageWords(found('cannotRun'))).toMatch(
      /^The agents' command line cannot run \(met under account second\) since /,
    );
    expect(outageWords(found('usageLimit'))).toMatch(/^The usage limit of account second was reached since /);
    // The windows the engine gives are those of the account of what is down, and are said with no other account's.
    const windows = { windows: ['seven_day'] };
    expect(outageWords({ ...found('usageLimit'), ...windows })).toMatch(
      /^The usage limit of account second \(seven_day\) was reached since /,
    );
    const before = { ...found('usageLimit'), ...windows, failure: 'usageLimit' as const, unchecked: true };
    expect(outageWords(before)).toMatch(/^The usage limit of account first was reached since /);
  });
});

describe("a run in the last column of a work's history", () => {
  const round = (tries: RanOn[]): Round => ({
    number: 1,
    began: 0,
    ended: 10,
    given: { kind: 'task' },
    back: null,
    spent: null,
    context: null,
    compactions: 0,
    session: null,
    tries: tries.map((ran) => ({ attempt: 1, filled: [], ran })),
    missed: null,
    estimated: false,
    judged: { cost: null, time: null },
  });
  const sonnet: RanOn = { level: '2', model: 'claude-sonnet-5-5', effort: 'high' };
  const opus: RanOn = { level: '3', model: 'claude-opus-5-5', effort: null };

  it('says how long a run took to its end, and an open one until now', () => {
    const end = { kind: 'finished' as const, at: 9, time: 70_000, writes: [] };
    expect(runTook({ time: 10_000, end }, 999_999)).toBe(60_000);
    expect(runTook({ time: 10_000, end: null }, 25_000)).toBe(15_000);
    expect(isOpen({ end: null })).toBe(true);
    expect(isOpen({ end })).toBe(false);
  });

  it("says what a run ran on by its latest round's last try that kept it, and nothing of a run no round of which kept it", () => {
    expect(ranLast({ rounds: [round([sonnet]), round([sonnet, opus])] })).toEqual(opus);
    // A round whose records keep no try, as an act of the engine's own, is passed over for the round before it.
    expect(ranLast({ rounds: [round([sonnet]), round([])] })).toEqual(sonnet);
    expect(ranLast({ rounds: [round([])] })).toBeNull();
    expect(ranLast({ rounds: [] })).toBeNull();
  });
});

describe('why a run ran, in words', () => {
  it('says each kind of cause, and a run is a way round when every reason was written by a cell after it', () => {
    expect(causeWords({ kind: 'noRecord' })).toBe('it had not run before');
    expect(causeWords({ kind: 'changed', block: 'plan', workedFrom: null, behind: false })).toBe('plan new to it');
    expect(causeWords({ kind: 'results', halts: [4, 5, 6] })).toBe('the results of the 3 calls it asked for came back');
    const behind = { kind: 'changed', block: 'opinions', workedFrom: 12, behind: true } as const;
    expect(causeWords(behind, true)).toBe('opinions changed since the v12 it last worked from, written by a cell after it: a way round');
    expect(isWayRound({ because: [behind] })).toBe(true);
    expect(isWayRound({ because: [] })).toBe(false);
  });

  it('calls a run with one cause from a cell after it among others from before no way round', () => {
    const behind = { kind: 'changed', block: 'opinions', workedFrom: 12, behind: true } as const;
    const because = [behind, { kind: 'changed', block: 'plan', workedFrom: 3, behind: false } as const];
    expect(isWayRound({ because })).toBe(false);
    expect(because.map((c) => causeWords(c, isWayRound({ because })))).toEqual([
      'opinions changed since the v12 it last worked from, written by a cell after it',
      'plan changed since the v3 it last worked from',
    ]);
  });

  it('says a call of an abandoned run with no result was withdrawn with it', () => {
    const row = { halt: 4, what: { kind: 'tool', name: 'shell', input: 'ls' } as const, made: 0, done: null, chars: null, time: null, size: null };
    expect(callState(row)).toBe(`made ${clock(0)}, no result yet`);
    expect(callState(row, true)).toBe(`made ${clock(0)}, withdrawn with its run`);
    expect(callState({ ...row, done: 12_000, chars: 3 }, true)).toBe(`made ${clock(0)}, done in 12s`);
  });
});

describe('what was taken, in words', () => {
  it('says times, dollars and tokens short', () => {
    expect(duration(45_000)).toBe('45s');
    expect(duration(252_000)).toBe('4m 12s');
    expect(duration(7_500_000)).toBe('2h 5m');
    expect(duration(4 * 86_400_000 + 3_600_000)).toBe('4d 1h');
    expect(dollars(420_000)).toBe('$0.42');
    expect(dollars(4_000)).toBe('<$0.01');
    expect(dollars(0)).toBe('$0.00');
    expect(tokens(812)).toBe('812');
    expect(tokens(1_234)).toBe('1.2k');
    expect(tokens(14_400)).toBe('14k');
    expect(tokens(1_200_000)).toBe('1.2M');
  });

  // What a round took is said in four kinds of token, and a fifth only where the records do not tell the first two
  // apart: the sum of the tokens is what was sent and came back.
  it('says the four kinds of token apart, and those the records do not tell apart only where there are some', () => {
    const took = {
      usdMicros: 420_000,
      inputTokens: 400,
      cacheWrittenTokens: 19_800,
      unsplitTokens: 0,
      cachedTokens: 14_100,
      outputTokens: 1_500,
      workingMs: 0,
      rounds: 1,
    };
    expect(spentKeys(took)).toEqual([
      ['usd_micros in dollars', '$0.42'],
      ['input_tokens', '400'],
      ['cache_written_tokens', '19,800'],
      ['cached_tokens', '14,100'],
      ['output_tokens', '1,500'],
      ['cached_tokens / (input_tokens + cache_written_tokens + cached_tokens)', '41%'],
    ]);
    expect(tokensWords(took)).toBe('400 in, 20k written to the cache, 14k from the cache, 1.5k out');
    const unsplit = { ...took, unsplitTokens: 6_000 };
    expect(spentKeys(unsplit).map(([key]) => key)).toEqual([
      'usd_micros in dollars',
      'input_tokens',
      'cache_written_tokens',
      'input_or_cache_written_tokens',
      'cached_tokens',
      'output_tokens',
      'cached_tokens / (input_tokens + cache_written_tokens + input_or_cache_written_tokens + cached_tokens)',
    ]);
    expect(spentKeys(unsplit)[3]).toEqual(['input_or_cache_written_tokens', '6,000']);
    expect(spentKeys(unsplit).at(-1)?.[1]).toBe('35%');
    expect(tokensWords(unsplit)).toBe(
      '400 in, 20k written to the cache, 6.0k in or written to the cache, not told apart, 14k from the cache, 1.5k out',
    );
  });

  // A count of tokens that is not all known is at least what it says, and no share is worked out from it; the cost,
  // where it is known, is said as it is.
  it('says tokens not all counted as at least so many, apart from a cost not known', () => {
    const took = {
      usdMicros: 420_000,
      unpriced: 0,
      uncounted: 1,
      inputTokens: 400,
      cacheWrittenTokens: 0,
      unsplitTokens: 0,
      cachedTokens: 1_100,
      outputTokens: 500,
      workingMs: 0,
      rounds: 1,
    };
    expect(spentWords(took)).toBe('$0.42 · at least 2.0k tokens');
    expect(tokensWords(took)).toBe(
      'at least 400 in, at least 0 written to the cache, at least 1.1k from the cache, at least 500 out',
    );
    const keys = spentKeys(took);
    expect(keys).toContainEqual(['input_tokens', 'at least 400']);
    expect(keys.at(-1)?.[1]).toBe('not known');
  });
});

describe('why a line began a new session, in words', () => {
  // The one test of the words of a session begun for what its agents are given: the context of the session it left is
  // said only where one was told.
  it('says the context of the session left where one was told, and nothing of it where none was', () => {
    const changed = 'a new one, the rules or the form of return its agents are given having changed since it began';
    expect(sessionWords({ kind: 'changed', context: 86_953 })).toBe(
      `${changed}, the session it left holding 87k tokens of context`,
    );
    expect(sessionWords({ kind: 'changed', context: null })).toBe(changed);
  });

  // The words of a session begun for another agents' program name the program the session left.
  it('names the program the session it left was begun with', () => {
    expect(sessionWords({ kind: 'program', was: 'claude' })).toBe(
      "a new one, its rounds running with another agents' program than claude",
    );
  });
});

describe('reasons said one after another', () => {
  it('each read as one sentence, a full stop given where it has none, an end in Chinese counted as one', () => {
    expect(sentence('The agent could not start')).toBe('The agent could not start.');
    expect(sentence('Which way? ')).toBe('Which way?');
    expect(sentence('It spent $4.')).toBe('It spent $4.');
    expect(sentence('选哪一种？')).toBe('选哪一种？');
    expect(sentence('先做这个。')).toBe('先做这个。');
    expect(sentence('快！')).toBe('快！');
    expect(plain('`merge` requires `verdict = yes`.')).toBe('merge requires verdict = yes.');
  });

  it('count what waits for the owner after its number, one way', () => {
    expect(waitCounted(1)).toBe('thing waits for the owner');
    expect(waitCounted(2)).toBe('things wait for the owner');
  });
});

describe('what the owner has not read of an item, in words', () => {
  it('counts the messages not read in one way, in the singular for one', () => {
    expect(unreadCount(1)).toBe('1 message you have not read');
    expect(unreadCount(3)).toBe('3 messages you have not read');
  });
});

describe('what a page says of a read that failed again, and of a flow file that could not be read', () => {
  it('says the list of each page that could not be read again, with why, and that what is shown is from before', () => {
    expect(readAgainWords('observations', 'a')).toBe('The observations could not be read again: a. What is shown is from before.');
    expect(readAgainWords('settings', 'b')).toBe('The settings could not be read again: b. What is shown is from before.');
    expect(readAgainWords('work', 'c')).toBe('The work could not be read again: c. What is shown is from before.');
    expect(readAgainWords('works', 'd')).toBe('The works could not be read again: d. What is shown is from before.');
  });

  it('says what an agent is sent that could not be read, and the flow shown without it, with why', () => {
    expect(agentSentUnreadable('agents/return.toml cannot be read')).toBe(
      'What an agent is sent could not be read, and the flow is shown without it: agents/return.toml cannot be read',
    );
  });

  it("says a tool's file that could not be read, with why", () => {
    expect(toolFileUnreadable('query.toml cannot be read')).toBe("The tool's file could not be read: query.toml cannot be read");
  });
});

describe('what the System view says of a read that failed, and of its spans', () => {
  it('says one failed read as its sentence, then that what is shown is from before', () => {
    expect(systemReadFailedWords([{ read: 'works', why: 'the server went away' }])).toBe(
      'The works could not be read: the server went away. What is shown is from before.',
    );
  });

  it('says each failed read in the order the view draws them, one after another', () => {
    expect(
      systemReadFailedWords([
        { read: 'works', why: 'a' },
        { read: 'engine', why: 'b' },
        { read: 'span', why: 'c' },
        { read: 'going', why: 'd' },
      ]),
    ).toBe(
      'The works could not be read: a. The engine could not be read: b. The span could not be read: c. What the rounds under way have come to could not be read: d. What is shown is from before.',
    );
  });

  // While All time is shown, the week under way is read apart for the Now part, and its read can fail on its own.
  it('says the week under way that could not be read, after the span and before the rounds under way', () => {
    expect(
      systemReadFailedWords([
        { read: 'span', why: 'c' },
        { read: 'week', why: 'e' },
        { read: 'going', why: 'd' },
      ]),
    ).toBe(
      'The span could not be read: c. The week under way could not be read: e. What the rounds under way have come to could not be read: d. What is shown is from before.',
    );
  });

  it('says a copy of the database that could not be read, with why', () => {
    expect(copiesFailedWords('HTTP 500')).toBe('could not be read: HTTP 500');
  });

  it('names each span and says its title', () => {
    expect(SPAN_WORDS).toEqual({
      week: { name: 'This week', title: "From this week's Monday" },
      '4w': { name: '4 weeks', title: 'From the Monday three weeks before this one' },
      all: { name: 'All time', title: 'Everything the engine recorded' },
    });
  });
});

describe('what a cost says where some of it is not known', () => {
  it('says $0.42 where all of it is known and says more is not known where some of it is not', () => {
    expect(costWords({ usdMicros: 420_000 })).toBe('$0.42');
    expect(costWords({ usdMicros: 420_000, unpriced: 0 })).toBe('$0.42');
    expect(costWords({ usdMicros: 420_000, unpriced: 2 })).toBe('$0.42 and more not known');
    expect(costWords({ usdMicros: 0, unpriced: 1 })).toBe('$0.00 and more not known');
  });
});

describe("what pointing at a project's architect's spend over the last 24 hours says", () => {
  it('says the amount, any of it not known, and whether it is far above the line of its own past days, or that there is none yet', () => {
    const line = { value: 2_000_000, samples: 21, scope: 'days' as const };
    const none = { usdMicros: 1_500_000, unpriced: false, line: null, past: false };
    expect(latelyWords({ ...none, days: 7, least: 19 })).toBe(
      'Spent over the last 24 hours: $1.50. Not judged yet: 7 of the 19 past days of its own a line needs have passed.',
    );
    expect(latelyWords({ ...none, days: 28, least: 19 })).toBe(
      'Spent over the last 24 hours: $1.50. Not judged: its 28 past days give no line, as it spent nothing on nearly all of them.',
    );
    expect(latelyWords({ ...none, days: 28, least: null })).toBe(
      'Spent over the last 24 hours: $1.50. No policy is loaded, so nothing judges it.',
    );
    expect(latelyWords({ usdMicros: 9_000_000, unpriced: true, line, past: true, days: 21, least: 19 })).toBe(
      'Spent over the last 24 hours: $9.00 and more not known. Far above what it usually spends: its line is $2.00, which 21 past days of its own give.',
    );
    expect(latelyWords({ usdMicros: 1_500_000, unpriced: false, line, past: false, days: 21, least: 19 })).toContain(
      'Within what it usually spends',
    );
    expect(latelyFigure({ usdMicros: 9_000_000, unpriced: true })).toBe('$9.00 and more');
  });
});

describe('what works spent in the last days, in words', () => {
  const spent = { works: 3, medianUsdMicros: 2_340_000, ninthDecileUsdMicros: 9_990_000, mostUsdMicros: 12_400_000 };

  // The days come with the figures, from the one place that asks for them: no sentence holds a number of its own. Fails where
  // a sentence says another number of days than it is given.
  it('says the days it is given in each sentence, and the day in the singular', () => {
    expect(SETTINGS_RUNNING_WORDS.spentSentence(spent, 30)).toBe(
      'In the last 30 days, half the works spent under $2.34, nine in ten under $9.99, and the most $12.',
    );
    expect(SETTINGS_RUNNING_WORDS.spentSentence({ ...spent, works: 1 }, 30)).toBe('In the last 30 days, one work spent $12.');
    expect(SETTINGS_RUNNING_WORDS.noWork(30)).toBe('No work spent anything in the last 30 days.');
    expect(SETTINGS_RUNNING_WORDS.noWork(1)).toBe('No work spent anything in the last day.');
    expect(SETTINGS_RUNNING_WORDS.spentSentence(spent, 1)).toContain('In the last day, ');
  });

  // A work's spend is compared with its budget, so the sentence is whole dollars from ten up, as the owner's sample writes it
  // ($18, not $18.00); a level's spend, which the Levels column writes with the same function, is whole from a hundred. Fails
  // where either bound is the other's, or where the sentence takes the Levels column's.
  it('writes the dollars works spent in cents below the bound it is given and whole from it, the Levels column’s a hundred dollars', () => {
    expect(spentDollars(18_000_000)).toBe('$18.00');
    expect(spentDollars(99_990_000)).toBe('$99.99');
    expect(spentDollars(125_400_000)).toBe('$125');
    expect(spentDollars(6_161_000_000)).toBe('$6,161');
    expect(spentDollars(0)).toBe('$0');
    expect(spentDollars(18_000_000, 10_000_000)).toBe('$18');
    expect(spentDollars(9_990_000, 10_000_000)).toBe('$9.99');
    expect(SETTINGS_RUNNING_WORDS.spentSentence({ ...spent, ninthDecileUsdMicros: 95_000_000 }, 7)).toContain('nine in ten under $95,');
  });
});

it('keeps the stopped exchange and its first pending version in the release action', () => {
  const roles = { sender: 'architect', recipient: 'engineer', version: 41 };
  const ends = { kind: 'releaseExchange', ...roles } as const;
  expect(actOf(ends)).toEqual(ends);
  const why = waitedWords({ kind: 'exchange', ...roles, runs: 3 });
  for (const part of ['owner or overseer', 'architect', 'engineer', '41', '3']) expect(why).toContain(part);
});

// The page names the overseer among the givers of what a work waits for, and `wf-agents wait` gives the overseer a line
// for the work: both read the cases in `crates/web/tests/waits-overseer.json`, each saying whether the work waits for the
// overseer, and the engine's side is held to the same file where the engine's state and reading are worked out. Fails
// where the state says "Waiting for" the overseer of a case that does not wait for it, or leaves it out of one that
// does, or where the owner's words are not said of a work that waits on the owner.
describe('what the state names the overseer for, as the engine gives the overseer a step', () => {
  interface Case {
    name: string;
    state: StateOf;
    waits?: Wait[];
    now: Now;
    overseer: boolean;
  }
  const cases = JSON.parse(waitsOverseerJson) as Case[];

  it('names the overseer in the state of exactly the works the cases say wait for it', () => {
    expect(cases.some((c) => c.overseer) && cases.some((c) => !c.overseer)).toBe(true);
    for (const c of cases) {
      const said = stateOf({ state: c.state, now: c.now, cells: [], waits: c.waits ?? [], pausedBy: null });
      expect(/\boverseer\b/.test(said.word), `${c.name}: ${said.word}`).toBe(c.overseer);
    }
  });

  it('says the owner of a work that waits on the owner, whoever else can make what it waits for hold', () => {
    for (const c of cases.filter((c) => c.state === 'owner')) {
      expect(stateOf({ state: c.state, now: c.now, cells: [], waits: c.waits ?? [], pausedBy: null }).word).toBe(STATE.owner);
    }
  });
});
