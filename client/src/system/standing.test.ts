import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import type { Spent, Summary, Wait, Waited } from '../works-api';
import { keyed } from '../testing';
import { fixtureItems } from '../works/fixtures';
import { changeables, problem, unquoted } from './settings/model';
import { fixtureSettings } from './fixtures';
import { STANDING_WORDS } from '../works/words';
import { cacheShare, mergeAverages, nextWeekStart, standingOf, summed, weekStarts } from './standing';

const spent = (usdMicros: number, inputTokens = 0, cachedTokens = 0, cacheWrittenTokens = 0, unsplitTokens = 0): Spent => ({
  usdMicros,
  inputTokens,
  cacheWrittenTokens,
  unsplitTokens,
  cachedTokens,
  outputTokens: 0,
  workingMs: 1000,
  rounds: 1,
});

/// A work doing this now, waiting on the owner for these, as the engine's list says.
const work = (now: Summary['now'], waits: Wait[] = []): Summary =>
  keyed({
    ...fixtureItems().items[0].work,
    now,
    paused: null,
    waits,
  });

const wait = (key: string): Wait => ({ key, why: `${key}.`, ends: { kind: 'resume' } });

describe('where a work stands', () => {
  it('names the tiles by the states\' own words', () => {
    expect(STANDING_WORDS.owner.name).toBe('Waiting for the owner');
    expect(STANDING_WORDS.others.name).toBe('Waiting for others');
    expect(STANDING_WORDS.stuck.name).toBe('Stuck');
    // A work whose state the engine could not work out has a tile of its own, named as its state is, and the stuck
    // tile's words do not cover it.
    expect(STANDING_WORDS.broken.name).toBe('Broken');
    expect(STANDING_WORDS.stuck.title).not.toContain('worked out');
  });

  it('is in one place, what needs the owner first, and nowhere once it has ended', () => {
    expect(standingOf(work({ kind: 'merged', time: 5000 }))).toBeNull();
    const completed = work({ kind: 'completed', time: 5000 });
    expect(completed.state).toBe('completed');
    expect(standingOf(completed)).toBeNull();
    expect(standingOf(work({ kind: 'cancelled', time: 5000 }))).toBeNull();
    expect(standingOf(work({ kind: 'fault', words: 'broken' }))).toBe('stuck');
    expect(standingOf(work({ kind: 'broken', words: 'the driver names no turn' }))).toBe('broken');
    // What the engine's list holds waits for the owner, the engine's pause among it.
    expect(standingOf(work({ kind: 'paused', ran: true, at: 'plan', by: 'engine', why: 'failed' }, [wait('pause')]))).toBe(
      'owner',
    );
    expect(standingOf(work({ kind: 'paused', ran: true, at: 'plan', by: 'owner', why: null }))).toBe('paused');
    // A pause no round of the work has begun before is not started, in a tile of its own named as the state is.
    expect(standingOf(work({ kind: 'paused', ran: false, at: 'plan', by: 'owner', why: null }))).toBe('notStarted');
    expect(STANDING_WORDS.notStarted.name).toBe('Not started');
    expect(STANDING_WORDS.notStarted.name).not.toBe(STANDING_WORDS.paused.name);
    expect(standingOf(work({ kind: 'round', cell: 'plan', run: 1, round: 1, since: 0 }))).toBe('running');
    const atLimit = { kind: 'halt', halt: 2, who: 'owner', what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } } } as const;
    expect(standingOf(work({ kind: 'waits', at: 'plan', on: [atLimit, { kind: 'slot' }] }, [wait('limit')]))).toBe('owner');
    expect(standingOf(work({ kind: 'waits', at: 'plan', on: [{ kind: 'slot' }] }))).toBe('due');
    // What the engine's list does not hold is not the owner's, whatever the work does.
    expect(standingOf(work({ kind: 'paused', ran: true, at: 'plan', by: 'engine', why: 'failed' }))).toBe('paused');
    // Only the engine pauses a work: the tile's words say so, and not that the owner paused it.
    expect(STANDING_WORDS.paused.title).not.toContain('by you');
    expect(STANDING_WORDS.paused.title).toContain('Paused by the engine');
    // An item on hold and one out of the running scope each stand in a tile of its own, named as the state is.
    expect(standingOf(work({ kind: 'onHold', ran: true, at: 'plan', hold: { from: 1, reason: 'After the release.', time: 0 }, on: [] }))).toBe('onHold');
    expect(standingOf(work({ kind: 'outOfScope', ran: false, at: 'plan' }))).toBe('outOfScope');
    expect(STANDING_WORDS.onHold.name).toBe('On hold');
    expect(STANDING_WORDS.outOfScope.name).toBe('Out of scope');
    expect(standingOf(work({ kind: 'next', cell: 'plan' }))).toBe('due');
    const tool = { kind: 'halt', halt: 3, who: null, what: { kind: 'tool', name: 'ci', input: '' } } as const;
    expect(standingOf(work({ kind: 'waits', at: 'build', on: [tool] }))).toBe('others');
    // A work held for main to move waits for what the owner does not give.
    const main = { kind: 'outside', source: 'main', cell: 'M1', why: 'What fails also fails on main.' } as const;
    expect(standingOf(work({ kind: 'waits', at: 'M2', on: [main] }))).toBe('others');
    // A work at its last cell that nothing new runs waits for no one: it is idle, in a tile of its own named as its
    // state is, which says what that is on pointing at it.
    const talks: Waited = { kind: 'new', block: 'talks', by: [{ kind: 'outside', source: 'talks' }] };
    expect(standingOf(work({ kind: 'waits', at: 'K1', on: [talks] }))).toBe('idle');
    expect(STANDING_WORDS.idle.name).toBe('Idle');
    expect(STANDING_WORDS.idle.title).toBe(
      'Nothing new to do: the work stands at its last cell until something new comes',
    );
    const stalled = { kind: 'stalled', at: 'M2', on: [{ test: 'checked = yes', words: 'checked = yes' }], by: [{ cell: 'M1', why: { kind: 'nothingNew' } }] } as const;
    // A stalled work is shown as a fault is.
    expect(standingOf(work({ ...stalled, on: [...stalled.on], by: [...stalled.by], why: 'x' }))).toBe('stuck');
  });
});

describe('the span', () => {
  // A time zone whose clocks go back an hour on 2026-10-25, inside the four weeks the test counts; CI runs in UTC,
  // where no week would be longer than another.
  const zone = process.env.TZ;
  beforeAll(() => {
    process.env.TZ = 'Europe/Berlin';
  });
  afterAll(() => {
    if (zone === undefined) delete process.env.TZ;
    else process.env.TZ = zone;
  });

  it("is this week, the four weeks to its end, or every week from the earliest, each from its Monday's midnight", () => {
    // A Thursday afternoon, in the browser's own time zone.
    const thursday = new Date(2026, 10, 12, 15, 30).getTime();
    const monday = (month: number, day: number) => new Date(2026, month, day).getTime();
    expect(weekStarts('week', thursday)).toEqual([monday(10, 9)]);
    // Midnight each Monday, wherever the clocks changed between them: the week the clocks went back in is an hour
    // longer than the others.
    const four = weekStarts('4w', thursday);
    expect(four).toEqual([monday(9, 19), monday(9, 26), monday(10, 2), monday(10, 9)]);
    const WEEK = 7 * 24 * 60 * 60 * 1000;
    expect(four.slice(1).map((start, i) => start - four[i])).toEqual([WEEK + 60 * 60 * 1000, WEEK, WEEK]);
    expect(nextWeekStart(thursday)).toBe(monday(10, 16));
    expect(weekStarts('all', thursday, new Date(2026, 9, 28, 10).getTime())).toEqual([
      monday(9, 26),
      monday(10, 2),
      monday(10, 9),
    ]);
    // A Sunday belongs to the week that began on the Monday before it.
    expect(weekStarts('week', new Date(2026, 10, 15, 23, 0).getTime())).toEqual([monday(10, 9)]);
  });
});

describe('what the span adds up to', () => {
  it('gives the share read from the cache, the averages of the merges, and sums', () => {
    expect(cacheShare(spent(0, 1000, 3000))).toBe(0.75);
    // What was written to the cache and what the records do not tell from it were sent, as what was sent fresh was.
    expect(cacheShare(spent(0, 500, 3000, 250, 250))).toBe(0.75);
    expect(cacheShare(spent(0))).toBeNull();
    expect(mergeAverages([])).toBeNull();
    expect(
      mergeAverages([
        { work: 1, item: 1, at: 5000, from: 1000, spent: spent(2_000_000) },
        { work: 2, item: 2, at: 9000, from: 7000, spent: spent(4_000_000) },
        { work: 3, item: 3, at: 9000, from: null, spent: spent(0) },
      ]),
    ).toEqual({ tookMs: 3000, usdMicros: 2_000_000 });
    expect(summed([{ spent: spent(10) }, { spent: null }, { spent: spent(5) }]).usdMicros).toBe(15);
  });

  it('sums every kind of token apart, the written to the cache and those not told apart too', () => {
    const sum = summed([
      { spent: { ...spent(10, 1, 100, 20, 300), outputTokens: 4 } },
      { spent: null },
      { spent: { ...spent(5, 2, 200, 40, 600), outputTokens: 8 } },
    ]);
    expect([sum.inputTokens, sum.cacheWrittenTokens, sum.unsplitTokens, sum.cachedTokens, sum.outputTokens]).toEqual([
      3, 60, 900, 300, 12,
    ]);
  });
});

describe('what a sum of spends says of the cost that is not known', () => {
  it('counts the rounds whose cost is more than it says, and says none where no round does', () => {
    const sum = summed([
      { spent: { ...spent(10), unpriced: 1 } },
      { spent: null },
      { spent: { ...spent(5), unpriced: 2 } },
      { spent: spent(1) },
    ]);
    expect(sum.usdMicros).toBe(16);
    expect(sum.unpriced).toBe(3);
    expect(summed([{ spent: spent(10) }, { spent: spent(5) }]).unpriced).toBeUndefined();
  });
});

describe('the settings the page changes', () => {
  it('are the keys the engine lets the page change, each with its value as the box shows it', () => {
    const keys = changeables(fixtureSettings());
    expect(keys.map((k) => [k.key, k.value, k.running, k.leftOut])).toEqual([
      ['owner.language', 'Chinese', null, false],
      ['engine.project', 'wf-agents', null, false],
      ['commits.name', 'wf-agents', null, false],
      ['commits.email', 'engine@example.com', null, false],
      ['github_app.app_id', '12345', null, false],
      ['github_app.installation_id', '67890', null, false],
      ['github_app.private_key', '/data/app.pem', null, false],
      ['agents.highest_level', '', null, true],
      ['agents.env', '["HTTPS_PROXY"]', null, false],
      ['agents.work_budget_usd', '5.0', null, false],
      ['agents.let_on_allowance_usd', '1.0', '1.0', true],
      ['agents.efforts.architect.K1.1', '', null, true],
      ['agents.efforts.architect.K1.2', '', null, true],
      ['agents.efforts.architect.K1.3', '', null, true],
      ['agents.efforts.engineer.R1.1', '', null, true],
      ['agents.efforts.engineer.R1.2', '', null, true],
      ['agents.efforts.engineer.R1.3', '', null, true],
      ['agents.efforts.engineer.I1.1', '', null, true],
      ['agents.efforts.engineer.I1.2', '', null, true],
      ['agents.efforts.engineer.I1.3', 'high', null, false],
      ['agents.efforts.engineer.T1.1', '', null, true],
      ['agents.efforts.engineer.T1.2', '', null, true],
      ['agents.efforts.engineer.T1.3', '', null, true],
      ['agents.subagents.most', '4', null, false],
      ['agents.levels.1.desc', 'Easy work', null, false],
      ['agents.levels.1.new_session_at', '', null, true],
      ['agents.levels.2.desc', 'Work of ordinary difficulty', null, false],
      ['agents.levels.2.new_session_at', '', null, true],
      ['agents.levels.3.desc', 'Hard work', null, false],
      ['agents.levels.3.new_session_at', '', null, true],
      ['agents.programs.claude.command', 'claude', null, false],
      ['agents.programs.claude.warm_minutes', '55', null, false],
      ['agents.programs.claude.compact_at.1', '500000', null, false],
      ['agents.programs.claude.compact_at.2', '500000', null, false],
      ['agents.programs.claude.compact_at.3', '500000', null, false],
      ['agents.programs.claude.models.1', 'claude-haiku-5-5', null, false],
      ['agents.programs.claude.models.2', 'claude-sonnet-5-5', null, false],
      ['agents.programs.claude.models.3', 'claude-opus-5-5', null, false],
      ['items.default_level', '2', null, false],
      ['items.root_level', '3', null, false],
      ['items.highest_level', '3', null, false],
      ['items.title_max', '20', null, false],
      ['items.children_warn', '10', null, false],
      ['items.children_max', '15', null, false],
      ['wait.turn_minutes', '30', null, false],
      ['wait.queued_minutes', '20', '20', true],
      ['wait.machine_minutes', '45', '45', true],
      ['machines.engine_only', '[]', '[]', true],
      ['backup.repository', '/backups/wf-agents.git', null, false],
      ['backup.keep', '20', '20', true],
      ['backup.gh', 'gh', '"gh"', true],
      ['projects.wf-agents.repo', '/path/to/wf-agents', null, false],
      ['projects.wf-agents.main', 'main', null, false],
      ['projects.wf-agents.slots', '3', '2', false],
      ['projects.wf-agents.github.repository', 'owner/wf-agents', null, false],
      ['projects.wf-agents.github.runners', '["github", "14900k"]', null, false],
      ['projects.site.repo', '/path/to/site', null, false],
      ['projects.site.main', 'trunk', null, false],
      ['projects.site.slots', '1', null, false],
      ['projects.site.github.repository', 'owner/site', null, false],
      ['projects.site.github.runners', '["github", "nuc"]', null, false],
      ['projects.notes.repo', '/path/to/notes', null, false],
      ['projects.notes.main', 'main', null, false],
      ['projects.notes.slots', '1', null, false],
      ['projects.notes.github.repository', 'owner/notes', null, false],
      ['projects.notes.github.runners', '["github"]', null, false],
      ['projects.drafts.repo', '/path/to/drafts', 'none', false],
      ['projects.drafts.main', 'main', 'none', false],
      ['projects.drafts.slots', '1', 'none', false],
      ['projects.drafts.github.repository', 'owner/drafts', 'none', false],
      ['projects.drafts.github.runners', '["github"]', 'none', false],
    ]);
    // A project's keys are the project's, and the installation's own have none.
    expect([...new Set(keys.flatMap((k) => (k.project === undefined ? [] : [k.project])))]).toEqual([
      'wf-agents',
      'site',
      'notes',
      'drafts',
    ]);
    expect(keys.filter((k) => k.project === undefined).every((k) => !k.key.startsWith('projects.'))).toBe(true);
    expect(unquoted('"a \\"b\\""')).toBe('a "b"');
    expect(unquoted("'c'")).toBe('c');
    expect(unquoted('12')).toBe('12');
  });

  it("refuse a value of another kind than the key's, and leave the rest to the engine", () => {
    const keys = changeables(fixtureSettings());
    const of = (key: string) => keys.find((k) => k.key === key)!;
    const named = { levels: ['1', '2', '3'] };
    expect(problem(of('projects.wf-agents.slots'), '4', named)).toBeNull();
    expect(problem(of('projects.wf-agents.slots'), '64', named)).toBeNull();
    // No slots at all is taken, as the engine's table of keys gives the slots no least: of the agents only the architect runs.
    expect(problem(of('projects.wf-agents.slots'), '0', named)).toBeNull();
    expect(problem(of('projects.wf-agents.slots'), '2.5', named)).toBe('projects.wf-agents.slots is a whole number');
    expect(problem(of('owner.language'), ' English', named)).toBeNull();
    expect(problem(of('owner.language'), 'Eng\nlish', named)).toBe('owner.language is a name on one line');
    expect(problem(of('items.highest_level'), '9', named)).toBe('items.highest_level is one of the levels: 1, 2, 3');
    expect(problem(of('agents.highest_level'), '9', named)).toBe('agents.highest_level is one of the levels: 1, 2, 3');
    expect(problem(of('agents.highest_level'), '3', named)).toBeNull();
    const price = { key: 'agents.programs.codex.prices.m.input', change: { kind: 'price' as const }, value: '', running: null, leftOut: true };
    expect(problem(price, '2.5', named)).toBeNull();
    expect(problem(price, '3', named)).toBeNull();
    for (const wrong of ['-1', '', 'one', '1e3']) {
      expect(problem(price, wrong, named)).toBe(
        'agents.programs.codex.prices.m.input is a number of dollars a million tokens, none below nothing',
      );
    }
  });

  it('refuse a value of a key that is dollars, a project or a list of names, as the route does', () => {
    const named = { levels: ['1', '2', '3'] };
    const key = (path: string, kind: 'dollars' | 'project' | 'names') => ({
      key: path,
      change: { kind },
      value: '',
      running: null,
      leftOut: true,
    });
    const dollars = key('commits.budget', 'dollars');
    expect(problem(dollars, '12.5', named)).toBeNull();
    expect(problem(dollars, '0', named)).toBeNull();
    for (const wrong of ['-1', '', 'ten', '1e3']) {
      expect(problem(dollars, wrong, named)).toBe('commits.budget is a number of dollars, none below nothing');
    }
    const project = key('engine.project', 'project');
    expect(problem(project, ' wf-agents ', named)).toBeNull();
    for (const wrong of ['', '  ', 'a\nb']) {
      expect(problem(project, wrong, named)).toBe('engine.project is the name of one of the projects');
    }
    const names = key('agents.env', 'names');
    for (const right of ['["A","B"]', 'A, B', 'A', '']) expect(problem(names, right, named)).toBeNull();
    for (const wrong of ['[1]', '["a\\nb"]', '[""]', 'A,,B', '["A"', 'A\nB']) {
      expect(problem(names, wrong, named), wrong).toBe('agents.env is a list of names, each on one line');
    }
  });
});
