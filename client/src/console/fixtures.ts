// Made-up items for looking at the console with no server behind it (`console.html?fixtures`), and for its tests: some
// thirty items, each with its one work, depending on each other in four layers, their works in every state a work can
// be in, on one made-up flow of an engineer's work; most of the project `wf-agents`, two of another, and one, added
// before items had projects, of none. What the owner does to a work changes it here, following its item, letting it go
// and clearing what is new in it too, and so does what the owner says in an item's talk with the architect, which is
// kept here too; the console is told as the interface's stream of changes would tell it.

import type { Block, Cell, Flow, Limits, Test } from '../api';
import type {
  Act,
  CellDetail,
  CellNow,
  CellState,
  Changed,
  Ends,
  Item,
  ItemHistory,
  Items,
  Now,
  Pauser,
  Pin,
  Question,
  Region,
  Remark,
  Spent,
  Step,
  Summary,
  TalkMessage,
  TalkAsked,
  TalkPage,
  Wait,
  Waited,
  WorkPage,
} from '../works-api';
import { outlineOf, stateKeyOf } from '../testing';
import { recordPartOf } from '../works/record';
import { itemName, workName } from '../works/words';
import { MOCK_REPLY, MOCK_SECTIONS } from './mock';
import type { Source } from './source';
import { talkOf, talkPageOf } from './talk';

const LIMITS: Limits = { runs: 3, returns: 2, calls: 40, leaves: 3 };

type CellIn = {
  id: string;
  title: string;
  line?: string | null;
  /// What an agent's cell's agent is told to do.
  task?: string;
  /// The engine's act that carries out an engine's cell.
  act?: string;
  inputs: string[];
  outputs: string[];
  /// The blocks among its outputs that every hand-in of it includes; none where it is left out.
  mustWrite?: string[];
  condition?: Cell['when'][number];
  preconditions?: Test[];
};

/// The flow of these cells in this order, with these blocks, who writes and reads each worked out as the compiler does.
function flowOf(
  name: string,
  cells: CellIn[],
  blocks: Record<string, { values?: string[]; people?: boolean; note?: boolean; outside?: string; shown?: boolean }>,
): Flow {
  const all: Cell[] = cells.map((c) => ({
    id: c.id,
    title: c.title,
    kind: c.line === null ? 'engine' : 'agent',
    line: c.line === undefined ? 'builder' : c.line,
    task: c.task ?? null,
    taskFile: null,
    act: c.act ?? null,
    effort: c.line === null ? null : 'high',
    takesMain: false,
    takesTurn: false,
    tools: [],
    when: c.condition ? [c.condition] : [],
    requires: (c.preconditions ?? []).map((test) => ({ on: 'test', test })),
    watches: c.inputs.map((b) => ({ name: b, blocks: [b], do: null })),
    reads: [],
    given:
      c.line === null ? [] : c.inputs.map((b) => ({ block: b, kind: 'lastAndLatest' as const, list: 'watches' as const })),
    outputs: c.outputs,
    mustWrite: c.mustWrite ?? [],
    limits: LIMITS,
  }));
  const tests = [
    ...new Map(
      all.flatMap((c) => c.requires.flatMap((k) => (k.on === 'test' ? [k.test] : []))).map((t) => [t.name, t]),
    ).values(),
  ];
  const named: Block[] = Object.keys(blocks)
    .sort()
    .map((b) => ({
      name: b,
      values: blocks[b].values ?? null,
      default: null,
      what: null,
      writtenBy: {
        cells: all.filter((c) => c.outputs.includes(b)).map((c) => c.id),
        people: blocks[b].people ?? false,
        note: blocks[b].note ?? false,
        outside: blocks[b].outside ?? null,
      },
      readBy: {
        cells: all.filter((c) => c.watches.some((w) => w.blocks.includes(b))).map((c) => c.id),
        conditions: all.filter((c) => c.when.some((k) => k.on === 'block' && k.block === b)).map((c) => c.id),
        tests: tests.filter((t) => t.reads.includes(b)).map((t) => t.name),
        shown: blocks[b].shown ?? false,
      },
    }));
  const lines = [...new Set(all.flatMap((c) => (c.line ? [c.line] : [])))].sort().map((l) => ({
    name: l,
    cells: all.filter((c) => c.line === l).map((c) => c.id),
    levelsAbove: 0,
    file: `lines/${l}.toml`,
    readsOnly: false,
    rules: [],
  }));
  return {
    name,
    limits: LIMITS,
    lines,
    tests,
    tools: [],
    groups: [],
    card: [],
    everyAgent: { reads: [], kinds: {} },
    cells: all,
    blocks: named,
  };
}

/// A named test that holds when each of these blocks, which the owner sets, says yes.
const test = (name: string, words: string, reads: string[]): Test => ({
  name,
  words,
  file: `tests/${name}.toml`,
  kind: 'all',
  reads,
  is: 'yes',
});

const PLAN_CONFIRMED = test('plan_confirmed', 'The owner confirmed the plan', ['plan_confirmed']);
const REQUEST_READ = test('request_read', 'The owner read what the item asks for', ['request_read']);
const MAY_MERGE = test('may_merge', 'The reviews are content and the owner lets it merge', ['content', 'merge_allowed']);

/// A precondition not met that the owner makes hold.
const owners = (t: Test): Waited => ({ kind: 'precondition', test: t.name, words: t.words, by: [{ kind: 'owner' }] });

/// What the engine says a work waits on the owner for, made up in the words beside the flows.
const wait = (key: string, why: string, ends: Ends): Wait => ({ key, why, ends });

/// The block a test reads that the owner writes, keeping the cell's `requires` from holding, as the engine says it.
const ruling = (t: Test, block: string): Wait =>
  wait(`write-${block}`, `\`${block}\` keeps \`test = ${t.name}\` from holding.`, {
    kind: 'write',
    block,
    value: 'yes',
  });

/// A made-up flow of an engineer's work: the initial research, deep research when it asks for it, the review of its
/// plan, the implementation once the owner confirmed the plan, the tests, the review of the code, a check with the
/// latest main, and the merge.
export const FLOW: Flow = flowOf(
  'building',
  [
    {
      id: 'research',
      title: 'Initial research',
      task: 'Research what the item asks for, and write the plan.\nSay whether it needs deep research.',
      preconditions: [REQUEST_READ],
      inputs: ['request', 'plan_opinions'],
      outputs: ['outline', 'needs_deep_research'],
    },
    {
      id: 'deep_research',
      title: 'Deep research',
      line: 'deep_research',
      task: 'Research what the plan leaves open, and write the solution.',
      condition: { on: 'block', block: 'needs_deep_research', value: 'yes' },
      inputs: ['outline', 'plan_review_on_deep_research'],
      outputs: ['solution'],
    },
    {
      id: 'review_plan',
      title: 'Review the plan',
      task: 'Review the solution and the plan against what the item asks for.',
      line: 'judge',
      condition: { on: 'block', block: 'needs_deep_research', value: 'yes' },
      inputs: ['outline', 'solution'],
      outputs: ['plan_review_on_deep_research'],
    },
    {
      id: 'implement',
      title: 'Implement',
      task: 'Implement the plan and the solution.',
      preconditions: [PLAN_CONFIRMED],
      inputs: ['outline', 'solution', 'code_opinions'],
      outputs: ['code'],
    },
    {
      id: 'test',
      title: 'Write the tests',
      task: 'Write the tests of the code.',
      inputs: ['code', 'test_opinions'],
      outputs: ['tests'],
    },
    {
      id: 'review_code',
      title: 'Review the code',
      task: 'Review the code and its tests, and say whether you are content.',
      line: 'judge',
      inputs: ['code', 'tests'],
      outputs: ['code_opinions', 'content'],
    },
    { id: 'check', title: 'Check with the latest main', line: null, act: 'check', inputs: ['code', 'main'], outputs: ['ci'] },
    {
      id: 'merge',
      title: 'Merge',
      line: null,
      act: 'merge',
      preconditions: [MAY_MERGE],
      inputs: ['ci', 'content'],
      outputs: [],
    },
  ],
  {
    request: { people: true, shown: true },
    plan_opinions: { people: true },
    outline: { shown: true },
    needs_deep_research: { values: ['yes', 'no'] },
    solution: { shown: true },
    plan_review_on_deep_research: { people: true },
    code: {},
    code_opinions: { people: true },
    tests: {},
    test_opinions: { people: true },
    content: { values: ['yes', 'no'] },
    main: { outside: 'main' },
    plan_confirmed: { values: ['yes', 'no'], people: true },
    request_read: { values: ['yes', 'no'], people: true },
    merge_allowed: { values: ['yes', 'no'], people: true },
    ci: { values: ['green', 'red'] },
  },
);

const ORDER = FLOW.cells.map((c) => c.id);
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

/// How each cell of the flow stands for a work at `at` in state `state`: the cells before it done, the deep research and
/// the review of its plan skipped unless `deep`, those after it not yet run.
function cellsAt(at: string | null, state: CellState, deep = true): CellNow[] {
  const here = at === null ? ORDER.length : ORDER.indexOf(at);
  return ORDER.map((cell, i): CellNow => {
    const skipped = !deep && (cell === 'deep_research' || cell === 'review_plan') && here > ORDER.indexOf('research');
    if (skipped) return { cell, state: 'skipped', finished: 0, record: null, open: null };
    if (i < here) return { cell, state: 'done', finished: 1, record: 10 + i, open: null };
    if (i === here) {
      const open = state === 'running' || state === 'resting' || state === 'calling' || state === 'failed' ? 40 + i : null;
      return { cell, state, finished: state === 'again' ? 1 : 0, record: state === 'again' ? 10 + i : null, open };
    }
    return { cell, state: 'notYet', finished: 0, record: null, open: null };
  });
}

const spentOf = (dollars: number, hours: number, rounds: number): Spent => ({
  usdMicros: Math.round(dollars * 1e6),
  inputTokens: rounds * 800,
  cacheWrittenTokens: rounds * 40_200,
  unsplitTokens: 0,
  cachedTokens: rounds * 30_000,
  outputTokens: rounds * 3_200,
  workingMs: Math.round(hours * HOUR),
  rounds,
});

/// Where made-up works' time went, one for each in turn: among them each wait the engine tells apart.
const BARS = [
  'mmmmmmttllmmmmmmmmttttggmmmmmmmm',
  'wwmmmnnuummmmmmmmmtttmmmmmmffmmm',
  'ssmmmmttttrrrrttmmmmmmmmm...mmmm',
];

/// Whether a made-up work has begun: a round is under way, or a cell of it has run.
const begun = (now: Now, cells: CellNow[]) =>
  now.kind === 'round' || cells.some((c) => c.state !== 'notYet' && c.state !== 'skipped');

/// A made-up item: its project is `wf-agents` where it names none; it is pinned to no account and holds before its merge
/// only where it says so.
type Made = {
  title: string;
  project?: string | null;
  account?: Pin;
  holds?: boolean;
  dependsOn: number[];
  work: Omit<Summary, 'item' | 'flow'>;
};

/// The made-up items, as they stand when the page opens; `start` is the time it is taken from.
export function fixtureItems(start = Date.now()): Items {
  let next = 1;
  /// A work added `hours` ago, last touched `quiet` minutes ago.
  const work = (
    now: Now,
    cells: CellNow[],
    o: { hours?: number; dollars?: number; rounds?: number; quiet?: number; paused?: Pauser; waits?: Wait[] } = {},
  ): Made['work'] => {
    const hours = o.hours ?? 2;
    return {
      number: next++,
      added: start - hours * HOUR,
      paused: o.paused ?? null,
      now,
      state: stateKeyOf({ now, cells, waits: o.waits ?? [] }),
      cells,
      waits: o.waits ?? [],
      spent: spentOf(o.dollars ?? 1.2, Math.min(hours, 1.5), o.rounds ?? 9),
      // None of its rounds was sent back, as the engine would count them.
      sentBack: 0,
      last: start - (o.quiet ?? 3) * MINUTE,
      // Its first round a little after it was added, and where its time went since, made up; none before it began.
      ...(begun(now, cells)
        ? { from: start - hours * HOUR * 0.9, bar: BARS[next % BARS.length] }
        : { from: null, bar: '' }),
    };
  };
  const round = (cell: string, minutes: number, number = 2): Now => ({
    kind: 'round',
    cell,
    run: 40 + ORDER.indexOf(cell),
    round: number,
    since: start - minutes * MINUTE,
  });
  const notStarted = cellsAt(ORDER[0], 'notYet');
  const items: Record<number, Made> = {
    1: {
      title: 'Run works without anyone watching',
      dependsOn: [5, 6, 7],
      work: work(
        { kind: 'waits', at: 'research', on: [{ kind: 'answer', question: 'stale-runs' }] },
        cellsAt('research', 'resting'),
        {
          hours: 9,
          dollars: 0.84,
          rounds: 4,
          quiet: 95,
          waits: [
            wait('answer-stale-runs', 'Should a stale run be abandoned at once or kept a day?', {
              kind: 'answer',
              question: 'stale-runs',
              version: 2,
            }),
          ],
        },
      ),
    },
    2: {
      title: 'See every work at one glance',
      dependsOn: [8, 9, 22],
      work: work(round('review_code', 6), cellsAt('review_code', 'running'), { hours: 30, dollars: 7.31, rounds: 61 }),
    },
    3: {
      title: 'Keep what each run costs',
      dependsOn: [11, 12],
      work: work({ kind: 'paused', ran: false, at: ORDER[0], by: 'owner', why: null }, notStarted, {
        hours: 1,
        dollars: 0,
        rounds: 0,
        paused: 'owner',
      }),
    },
    4: {
      title: 'Let the owner write to any cell',
      dependsOn: [13, 9],
      // Paused by the engine: the implementation's last round failed.
      work: work(
        {
          kind: 'paused',
          ran: true,
          at: 'implement',
          by: 'engine',
          why: "the agent's program exited with an error: the session could not be resumed",
        },
        cellsAt('implement', 'failed'),
        {
          hours: 50,
          dollars: 3.02,
          rounds: 22,
          paused: 'engine',
          waits: [
            wait(
              'pause',
              "The engine paused the work. The agent's program exited with an error: the session could not be resumed.",
              { kind: 'resume' },
            ),
          ],
        },
      ),
    },
    5: {
      title: 'Restart a lost session',
      dependsOn: [14, 15],
      work: work(round('implement', 18, 3), cellsAt('implement', 'running', false), {
          hours: 0.7,
          dollars: 2.4,
          rounds: 17,
          paused: 'owner',
        }),
    },
    6: {
      title: 'Abandon a stale run',
      dependsOn: [],
      work: work(
          {
            kind: 'waits',
            at: 'check',
            on: [{ kind: 'halt', halt: 31, who: null, what: { kind: 'tool', name: 'ci', input: 'the full CI' } }],
          },
          cellsAt('check', 'resting', false),
          { hours: 5, dollars: 4.1, rounds: 38 },
        ),
    },
    7: {
      title: 'Walk the flow from its first cell',
      dependsOn: [16, 24],
      work: work(
          { kind: 'waits', at: 'implement', on: [owners(PLAN_CONFIRMED)] },
          cellsAt('implement', 'notYet'),
          { hours: 3, dollars: 1.9, rounds: 14, quiet: 40, waits: [ruling(PLAN_CONFIRMED, 'plan_confirmed')] },
        ),
    },
    8: {
      title: 'Draw the items as a tree',
      project: 'Whitefoot',
      dependsOn: [17, 22],
      work: work(round('deep_research', 2), cellsAt('deep_research', 'running'), { hours: 0.4, dollars: 0.62, rounds: 5 }),
    },
    9: {
      title: 'Read changes as they happen',
      dependsOn: [18],
      work: work(
          { kind: 'fault', words: 'The agent of the line engineer could not be started' },
          cellsAt('test', 'resting'),
          { hours: 20, dollars: 3.3, rounds: 26 },
        ),
    },
    10: {
      title: 'Show the cells a work went through',
      dependsOn: [],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done'), { hours: 70, dollars: 6.2, rounds: 48 }),
    },
    11: {
      title: 'Count the tokens of each round',
      dependsOn: [],
      work: work(
          {
            kind: 'waits',
            at: 'research',
            on: [
              { kind: 'halt', halt: 3, who: null, what: { kind: 'tool', name: 'ci', input: 'all' } },
            ],
          },
          cellsAt('research', 'calling'),
          { hours: 0.3, dollars: 0.21, rounds: 2 },
        ),
    },
    12: {
      title: 'Show the cost of a work',
      dependsOn: [11],
      work: work({ kind: 'waits', at: 'review_plan', on: [{ kind: 'limit', runs: 3, by: 'judge' }] }, cellsAt('review_plan', 'again'), {
          hours: 26,
          dollars: 9.8,
          rounds: 70,
          quiet: 300,
          waits: [
            wait('limit', '`judge` sent the cell back, 3 in a row, which is its limit.', {
              kind: 'letGo',
              cell: 'review_plan',
            }),
          ],
        }),
    },
    13: {
      title: 'Pick the block a remark goes to',
      dependsOn: [19, 25],
      work: work({ kind: 'next', cell: 'test' }, cellsAt('test', 'notYet', false), { hours: 1.5, dollars: 1.1 }),
    },
    14: {
      title: "Keep the session's id with its line",
      dependsOn: [],
      work: work(round('research', 1, 1), cellsAt('research', 'running'), { hours: 0.05, dollars: 0.03, rounds: 0 }),
    },
    15: {
      title: 'Write a lost session as a change of the outside',
      dependsOn: [],
      work: work(
          { kind: 'waits', at: 'merge', on: [owners(MAY_MERGE)] },
          cellsAt('merge', 'notYet'),
          { hours: 7, dollars: 5.05, rounds: 44, quiet: 25, waits: [ruling(MAY_MERGE, 'merge_allowed')] },
        ),
    },
    16: {
      title: 'Name the tests a precondition reads',
      dependsOn: [],
      work: work({ kind: 'cancelled', time: start - 5 * HOUR }, cellsAt('implement', 'notYet'), { hours: 12, dollars: 0.9, rounds: 8 }),
    },
    17: {
      title: 'Snap the columns as they scroll',
      project: 'Whitefoot',
      dependsOn: [],
      work: work(round('test', 31, 4), cellsAt('test', 'running'), { hours: 4, dollars: 3.75, rounds: 33 }),
    },
    18: {
      title: 'Send an event for each write',
      dependsOn: [20, 21],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done', false), { hours: 40, dollars: 4.4, rounds: 37 }),
    },
    19: {
      title: 'List the blocks people write',
      dependsOn: [],
      work: work(round('research', 4), cellsAt('research', 'running'), { hours: 0.1, dollars: 0.12, rounds: 1 }),
    },
    20: {
      title: 'Keep one stream open for each page',
      dependsOn: [],
      work: work(
          {
            kind: 'waits',
            at: 'implement',
            on: [
              { kind: 'halt', halt: 12, who: 'owner', what: { kind: 'atLimit', limit: { of: 'returns', sentBack: 2 } } },
              owners(PLAN_CONFIRMED),
            ],
          },
          cellsAt('implement', 'resting'),
          {
            hours: 2.5,
            dollars: 2.2,
            rounds: 19,
            quiet: 12,
            waits: [
              wait('limit', "The cell's run had 2 returns sent back, which is its limit.", { kind: 'goOn', halt: 12 }),
              ruling(PLAN_CONFIRMED, 'plan_confirmed'),
            ],
          },
        ),
    },
    21: {
      title: 'Store the versions of each block',
      // Added before items had projects.
      project: null,
      dependsOn: [],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done'), { hours: 90, dollars: 8.1, rounds: 59 }),
    },
    22: {
      title: 'Try a second layout of the tree',
      dependsOn: [23],
      work: work({ kind: 'cancelled', time: start - 5 * HOUR }, cellsAt('deep_research', 'notYet'), { hours: 60, dollars: 1.4, rounds: 11 }),
    },
    23: {
      title: 'Measure how long a frame of the tree takes',
      dependsOn: [],
      work: work({ kind: 'next', cell: 'research' }, notStarted, { hours: 0.02, dollars: 0, rounds: 0 }),
    },
    24: {
      title: 'Check a setting before it is saved',
      dependsOn: [],
      work: work({ kind: 'fault', words: 'The flow names a block no cell writes' }, notStarted, {
        hours: 0.2,
        dollars: 0,
        rounds: 0,
      }),
    },
    25: {
      title: 'Say which cell a note goes to',
      dependsOn: [],
      work: work({ kind: 'waits', at: 'research', on: [owners(REQUEST_READ)] }, notStarted, {
        hours: 0.5,
        dollars: 0,
        rounds: 0,
        waits: [ruling(REQUEST_READ, 'request_read')],
      }),
    },
    // Items that ended, each under the item that depends on it, and folds. 26 is open, its work not begun; under it
    // 27, done, folded as nothing under it is open; 28, open, unfolded over 32, whose work runs; and 29, cancelled,
    // folded over 33, done, and 34, cancelled. 35 is cancelled, and no item depends on it.
    26: {
      title: 'Fold the items under an item',
      dependsOn: [27, 28, 29],
      work: work({ kind: 'next', cell: 'research' }, notStarted, { hours: 40, dollars: 0, rounds: 0 }),
    },
    27: {
      title: 'Count the items under a fold',
      dependsOn: [30, 31],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done', false), { hours: 30, dollars: 3.4, rounds: 25 }),
    },
    28: {
      title: 'Keep a cancelled item where it stood',
      dependsOn: [32],
      work: work({ kind: 'next', cell: 'research' }, notStarted, { hours: 6, dollars: 0, rounds: 0 }),
    },
    29: {
      title: 'Hide the cancelled roots',
      dependsOn: [33, 34],
      work: work({ kind: 'cancelled', time: start - 5 * HOUR }, cellsAt('deep_research', 'notYet'), { hours: 50, dollars: 0.6, rounds: 4 }),
    },
    30: {
      title: 'Draw a fold as a dot',
      dependsOn: [],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done', false), { hours: 36, dollars: 2.1, rounds: 18 }),
    },
    31: {
      title: 'Keep what the owner folds',
      dependsOn: [],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done'), { hours: 34, dollars: 1.7, rounds: 15 }),
    },
    32: {
      title: 'Keep the dependencies on a cancelled item',
      dependsOn: [],
      work: work(round('implement', 9), cellsAt('implement', 'running'), { hours: 5, dollars: 2.6, rounds: 21 }),
    },
    33: {
      title: 'List the cancelled items apart',
      dependsOn: [],
      work: work({ kind: 'merged', time: start - 3 * HOUR }, cellsAt(null, 'done', false), { hours: 60, dollars: 1.2, rounds: 10 }),
    },
    34: {
      title: 'Show the cancelled items in a column of their own',
      dependsOn: [],
      work: work({ kind: 'cancelled', time: start - 5 * HOUR }, cellsAt('research', 'notYet'), { hours: 70, dollars: 0.2, rounds: 2 }),
    },
    35: {
      title: 'Try the tree as a flat list',
      account: { account: 'gpt-2', program: 'codex' },
      holds: true,
      dependsOn: [],
      work: work({ kind: 'cancelled', time: start - 5 * HOUR }, cellsAt('research', 'notYet'), { hours: 80, dollars: 0.3, rounds: 2 }),
    },
  };
  return {
    items: withMains(
      Object.entries(items).map(
        ([n, m]): Item => ({
          number: Number(n),
          title: m.title,
          level: '2',
          project: m.project === undefined ? 'wf-agents' : m.project,
          added: m.work.added,
          dependsOn: m.dependsOn,
          mainDependent: null,
          ...(m.account === undefined ? {} : { account: m.account }),
          ...(m.holds === true ? { holdsBeforeMerge: true } : {}),
          work: { ...m.work, item: Number(n), flow: FLOW.name },
        }),
      ),
    ),
  };
}

/// A message said in an item's talk, as the made-up items keep it: whether the other side answered it is worked out as
/// the talk is read, from how far each side had read, as the engine works it out.
type TalkSaid = Omit<TalkMessage, 'answered'>;

/// The name of the made-up project of every state a work can stand in.
export const STATES_PROJECT = 'States';

/// The made-up project of every state a work can stand in (`?fixtures&states`): the items numbered from 3000 and their
/// works from 30000, each titled by the state it stands in, so that how each is drawn can be looked at side by side;
/// groups of an item over items in mixed states, to look at what an item over others takes from them; and a larger
/// tree of a hundred or so items in states drawn at random, the same each time, to look at the tree as a whole. With
/// them, by the item, what was said in the talks of some of them, the question each work that waits for one asks, and
/// why each cancelled with a reason was cancelled.
export function stateItems(start = Date.now()): {
  items: Item[];
  talks: Map<number, TalkSaid[]>;
  questions: Map<number, Question[]>;
  cancels: Map<number, string>;
} {
  const project = STATES_PROJECT;
  let number = 3000;
  let workNumber = 30000;
  let seed = 11;
  const random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const items: Item[] = [];
  // The questions put to the owner, by the item whose work waits for them; and why each item cancelled with a reason was
  // cancelled.
  const questions = new Map<number, Question[]>();
  const cancels = new Map<number, string>();
  const call = (o: Partial<Extract<Waited, { kind: 'halt' }>> = {}): Waited => ({
    kind: 'halt',
    halt: 7,
    who: null,
    what: { kind: 'tool', name: 'run_tests', input: 'all' },
    made: start - 4 * MINUTE,
    ...o,
  });
  const outage: Waited = {
    kind: 'agents',
    outage: {
      service: 'agents',
      failure: 'usageLimit',
      why: 'the account reached its usage limit',
      work: 30000,
      run: 1,
      round: 1,
      since: start - 40 * MINUTE,
      checked: null,
      until: { kind: 'checked', at: start + 2 * HOUR },
      holds: true,
      mayMove: false,
      unchecked: false,
    },
  };
  /// How a work stands, the question it waits for the owner to answer, where it waits for one, and why its item was
  /// cancelled, where it was and a reason was given.
  type State = { now: Now; cells: CellNow[]; waits?: Wait[]; paused?: Pauser; asks?: Question; why?: string };
  /// A work that waits at `cell` for the owner's answer to the question `q`, as it stands at its version, which
  /// recommends the first option; `why` is what the wait says.
  const asking = (
    cell: string,
    why: string,
    q: { name: string; version: number; engine: boolean; ask: string; options: [string, string][]; remark?: Remark },
  ): State => ({
    now: { kind: 'waits', at: cell, on: [{ kind: 'answer', question: q.name }] },
    cells: cellsAt(cell, 'resting'),
    waits: [wait(`answer-${q.name}`, why, { kind: 'answer', question: q.name, version: q.version })],
    asks: {
      name: q.name,
      cell,
      version: q.version,
      engine: q.engine,
      waits: true,
      withdrawn: null,
      ask: q.ask,
      options: q.options.map(([does, follows]) => ({ does, follows })),
      recommends: 1,
      answer: null,
      ...(q.remark === undefined ? {} : { remark: q.remark }),
    },
  });
  /// How a work stands, by a name of the state the owner reads.
  const states: Record<string, State> = {
    问题等你回答: asking('research', 'Which of two scopes should the work take?', {
      name: 'scope',
      version: 1,
      engine: false,
      ask: 'Which of two scopes should the work take?',
      options: [
        ['The console alone', 'the console takes the counts from the event; the works list keeps its timer.'],
        ['The console and the works list', 'both drop the timer, and the work changes twice as many files.'],
      ],
      remark: {
        version: 1,
        at: start - 12 * MINUTE,
        text:
          '建议选 1。两处都改要动一倍的文件，works list 的定时器没有坏；#57「在工作页显示各评审的结论和对话」正要改它，到时一起去掉。',
      },
    }),
    // As the engine asks it (`flow/agents/asks.toml`).
    改了受保护文件等你批准: asking('merge', 'This work changes files the project protects.', {
      name: 'protected_files',
      version: 2,
      engine: true,
      ask: 'This work changes files the project protects.\n\n`flow/agents/rules/general.md` (+12 −9 words): it gives none.',
      options: [
        ['Let it merge', 'the change merges with the work as it stands.'],
        [
          'Take it back',
          'the work takes the change back. It does not merge while it changes these files, unless you let a change to them merge.',
        ],
      ],
      // Asked anew since the remark was written.
      remark: {
        version: 1,
        at: start - 3 * HOUR,
        text: '建议选 1。general.md 加的 12 个词只有一句，说的是以前每轮都有人做错的事；少的 9 个词是它替掉的。',
      },
    }),
    退回到了上限等你放行: {
      now: { kind: 'waits', at: 'review_plan', on: [{ kind: 'limit', runs: 3, by: 'judge' }] },
      cells: cellsAt('review_plan', 'again'),
      waits: [wait('limit', 'The cell ran 3 times in a row.', { kind: 'letGo', cell: 'review_plan' })],
    },
    前提条件要你写: {
      now: { kind: 'waits', at: 'implement', on: [owners(PLAN_CONFIRMED)] },
      cells: cellsAt('implement', 'notYet'),
      waits: [ruling(PLAN_CONFIRMED, 'plan_confirmed')],
    },
    超出预算被引擎暂停: {
      now: { kind: 'paused', ran: true, at: 'implement', by: 'engine', why: 'the work spent more than it may' },
      cells: cellsAt('implement', 'resting'),
      paused: 'engine',
      waits: [wait('pause', 'The engine paused the work: it spent more than it may.', { kind: 'resume' })],
    },
    引擎出错: { now: { kind: 'fault', words: 'The agent could not be started' }, cells: cellsAt('test', 'resting') },
    算不出状态: { now: { kind: 'broken', words: 'a record could not be read' }, cells: cellsAt('test', 'resting') },
    走不下去: {
      now: { kind: 'stalled', at: 'test', on: [], by: [], why: 'no cell can run' },
      cells: cellsAt('test', 'resting'),
    },
    代理这一轮在跑: { now: { kind: 'round', cell: 'implement', run: 44, round: 2, since: start - 6 * MINUTE }, cells: cellsAt('implement', 'running') },
    CI作业在机器上跑: {
      now: { kind: 'waits', at: 'test', on: [call({ at: 'https://example.invalid/run/1' })] },
      cells: cellsAt('test', 'calling'),
    },
    测量在跑: {
      now: {
        kind: 'waits',
        at: 'test',
        on: [call({ what: { kind: 'tool', name: 'run_tests', input: 'measure' }, at: 'https://example.invalid/run/2' })],
      },
      cells: cellsAt('test', 'calling'),
    },
    等空槽位: { now: { kind: 'waits', at: 'implement', on: [{ kind: 'slot' }] }, cells: cellsAt('implement', 'resting') },
    等轮到合并: {
      now: { kind: 'waits', at: 'merge', on: [{ kind: 'turn', holder: 30001, lot: [30001], since: start - 10 * MINUTE }] },
      cells: cellsAt('merge', 'notYet'),
    },
    CI作业等空闲机器: {
      now: { kind: 'waits', at: 'test', on: [call({ at: 'https://example.invalid/run/3', queuedFor: '14900K' })] },
      cells: cellsAt('test', 'calling'),
    },
    测量等机器轮到它: {
      now: {
        kind: 'waits',
        at: 'test',
        on: [call({ machine: { machine: '14900K', since: start - 20 * MINUTE, behind: 30002 } })],
      },
      cells: cellsAt('test', 'calling'),
    },
    GitHub限额稍后重试: {
      now: {
        kind: 'waits',
        at: 'test',
        on: [call({ held: { until: start + 5 * MINUTE, failed: 2, obstacle: 'limit' } })],
      },
      cells: cellsAt('test', 'calling'),
    },
    上一轮临时失败等重试: {
      now: {
        kind: 'waits',
        at: 'implement',
        on: [{ kind: 'halt', halt: 9, who: null, what: { kind: 'wait', until: start + 3 * MINUTE, failed: 1, obstacle: null } }],
      },
      cells: cellsAt('implement', 'failed'),
    },
    账号额度用完等重置: { now: { kind: 'waits', at: 'implement', on: [outage] }, cells: cellsAt('implement', 'resting') },
    等main前进: {
      now: { kind: 'waits', at: 'merge', on: [{ kind: 'outside', source: 'main', cell: 'merge', why: 'main has to move' }] },
      cells: cellsAt('merge', 'resting'),
    },
    引擎正在重启: {
      now: { kind: 'waits', at: 'implement', on: [{ kind: 'stopping', since: start - MINUTE }] },
      cells: cellsAt('implement', 'resting'),
    },
    还没开始: {
      now: { kind: 'paused', ran: false, at: ORDER[0], by: 'owner', why: null },
      cells: cellsAt(ORDER[0], 'notYet'),
      paused: 'owner',
    },
    做到一半被你暂停: {
      now: { kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null },
      cells: cellsAt('implement', 'resting'),
      paused: 'owner',
    },
    合并了: { now: { kind: 'merged', time: start - 2 * HOUR }, cells: cellsAt(null, 'done') },
    取消了: {
      now: { kind: 'cancelled', time: start - 26 * HOUR },
      cells: cellsAt('implement', 'notYet'),
      why: 'Joined into the item that moves the timer out of `client/src/console`, which does the same.',
    },
    取消了没给原因: { now: { kind: 'cancelled', time: start - 30 * HOUR }, cells: cellsAt('research', 'notYet') },
  };
  const waitsFor = (on: number[]): { now: Now; cells: CellNow[] } => ({
    now: { kind: 'waits', at: ORDER[0], on: [{ kind: 'items', items: on }] },
    cells: cellsAt(ORDER[0], 'notYet'),
  });
  /// An item of `title` whose work stands as `state`, depending on `on`, numbered next; gives its number.
  const add = (title: string, state: State, on: number[] = []) => {
    const n = number++;
    if (state.asks !== undefined) questions.set(n, [structuredClone(state.asks)]);
    if (state.why !== undefined) cancels.set(n, state.why);
    const begun = state.now.kind === 'round' || state.cells.some((c) => c.state !== 'notYet' && c.state !== 'skipped');
    const summary: Summary = {
      number: workNumber++,
      item: n,
      flow: FLOW.name,
      added: start - 5 * HOUR,
      paused: state.paused ?? null,
      now: state.now,
      state: stateKeyOf({ now: state.now, cells: state.cells, waits: state.waits ?? [] }),
      cells: state.cells,
      waits: state.waits ?? [],
      spent: spentOf(1.5, 1, 12),
      // None of its rounds was sent back, as the engine would count them.
      sentBack: 0,
      last: start - 4 * MINUTE,
      ...(begun ? { from: start - 4 * HOUR, bar: BARS[n % BARS.length] } : { from: null, bar: '' }),
    };
    items.push({
      number: n,
      title,
      level: '2',
      project,
      added: summary.added,
      dependsOn: on,
      mainDependent: null,
      work: summary,
    });
    return n;
  };
  /// An item over the items `on`, titled `title`, its work waiting for them.
  const over = (title: string, on: number[]) => add(title, waitsFor(on), on);
  // Every state, under an item of its colour.
  const names = Object.keys(states);
  const of = (from: string, to: string) => names.slice(names.indexOf(from), names.indexOf(to) + 1);
  const each = (list: string[]) => list.map((name) => add(name, states[name]));
  over('红：卡在你这里', each(of('问题等你回答', '走不下去')));
  over('蓝：系统在干活', each(of('代理这一轮在跑', '测量在跑')));
  over('黄：在排队', each(of('等空槽位', '引擎正在重启')));
  over('灰：不会自己动', [...each(of('还没开始', '做到一半被你暂停')), over('在等依赖的条目', each(['还没开始']))]);
  over('结束', each(of('合并了', '取消了没给原因')));
  // What an item over others takes from them.
  const s = (name: string) => add(name, states[name]);
  const blueRed = over('下面有蓝有红：取蓝', [s('代理这一轮在跑'), s('问题等你回答')]);
  const redYellow = over('下面有红有黄：取红', [s('问题等你回答'), s('等空槽位')]);
  const yellows = over('下面全是黄：取黄', [s('等轮到合并'), s('CI作业等空闲机器')]);
  const greys = over('下面都不动：灰', [s('还没开始'), s('做到一半被你暂停')]);
  const pausedOver = add('被你暂停，下面在跑：灰', states['还没开始'], [s('代理这一轮在跑'), s('等空槽位')]);
  over('父条目取下面最急的', [blueRed, redYellow, yellows, greys, pausedOver]);
  // A larger tree, its works in states drawn at random, weighted as a project's mostly are.
  const weights: [string, number][] = [
    ['还没开始', 30],
    ['做到一半被你暂停', 8],
    ['代理这一轮在跑', 9],
    ['CI作业在机器上跑', 4],
    ['等空槽位', 6],
    ['等轮到合并', 3],
    ['CI作业等空闲机器', 3],
    ['问题等你回答', 6],
    ['改了受保护文件等你批准', 2],
    ['退回到了上限等你放行', 1],
    ['合并了', 10],
  ];
  const total = weights.reduce((t, [, w]) => t + w, 0);
  const pick = () => {
    let r = random() * total;
    for (const [name, w] of weights) if ((r -= w) < 0) return name;
    return weights[0][0];
  };
  const roots = ['首发版', '性能', '工具链', '文档', '下游项目'];
  for (const root of roots) {
    const parts = Array.from({ length: 3 + Math.floor(random() * 3) }, (_, k) => {
      const leaves = Array.from({ length: 2 + Math.floor(random() * 5) }, (_, j) => {
        const name = pick();
        return add(`${root} ${k + 1}.${j + 1} ${name}`, states[name]);
      });
      return over(`${root} 第${k + 1}部分`, leaves);
    });
    over(root, parts);
  }
  // What the owner follows, each with a star on its card, as the page is looked at with the mocks, whose made-up body
  // the areas new name (`MOCK_SECTIONS`): a work under way with a section new, drawn in its window, and a made-up reply
  // unread (`MOCK_REPLY`), counted on its card; one merged with a section new and one cancelled, which stand whatever the boxes
  // tick; the two items with a talk; and under one item that does not move a followed item that does not either, which
  // keeps `o` from folding it, beside one with nothing followed under it, which `o` folds.
  const follow = (n: number, news: Region[] = [], unread: Region[] = []): number => {
    const w = (items.find((i) => i.number === n) as Item).work;
    Object.assign(w, { followed: true, news, unreadMessages: unread, seen: FOLLOWED_SEEN });
    return n;
  };
  // Two talks with the architect, each in an item the owner spoke in, which follows it: in one the owner asked and the
  // architect's answer is new, counted on the card; in the other the owner's last words wait for the architect's
  // answer, and nothing is new. Every other item has no talk.
  const talks = new Map<number, TalkSaid[]>();
  const ago = (minutes: number) => start - minutes * MINUTE;
  const answered = follow(add('架构师回答了你的问题', states['代理这一轮在跑']), [], [{ kind: 'talk', n: 2 }]);
  talks.set(answered, [
    { n: 1, at: ago(50), from: 'owner', after: 0, text: '这个条目为什么又回到了实现？' },
    {
      n: 2,
      at: ago(5),
      from: 'architect',
      after: 1,
      text: '评审要它把旧的计数一起改掉，实现在做第二轮。改动不大，预计一小时内能合并。',
    },
  ]);
  const waiting = follow(add('你的话架构师还没回答', states['做到一半被你暂停']));
  talks.set(waiting, [
    {
      n: 1,
      at: ago(180),
      from: 'architect',
      after: 0,
      text: '这个条目和另一个条目改同一个文件，我先暂停了它，等那个合并以后再放行。',
    },
    { n: 2, at: ago(20), from: 'owner', after: 1, text: '那个已经合并了，可以放行了吗？' },
  ]);
  // Each summary says the number of its talk's latest message, as the engine's does.
  for (const [n, said] of talks) (items.find((i) => i.number === n) as Item).work.talked = said.length;
  const [, , plan] = MOCK_SECTIONS;
  over('跟进的条目', [
    follow(
      s('代理这一轮在跑'),
      [{ kind: 'section', block: plan, read: FOLLOWED_READ }],
      [{ kind: 'reply', block: MOCK_REPLY.block, at: MOCK_REPLY.at, version: MOCK_REPLY.version }],
    ),
    follow(s('合并了'), [{ kind: 'section', block: plan, read: null }]),
    follow(s('取消了')),
    answered,
    waiting,
    over('下面有跟进的条目，都不动', [follow(s('做到一半被你暂停')), s('还没开始')]),
    over('下面没有跟进的条目，都不动', [s('做到一半被你暂停'), s('还没开始')]),
  ]);
  return { items, talks, questions, cancels };
}

/// The latest place of each made-up work the owner follows: the sections new in its card stand before it, and a clear up
/// to it clears them all.
const FOLLOWED_SEEN = 20;

/// The place of the version of the made-up plan that a made-up work counts as read: the plan of the work under way is
/// new with an earlier version to be compared with, and the plan of the work merged has none, so that it is lit whole.
const FOLLOWED_READ = 12;

/// The made-up items, each some item depends on given its main dependent, which the engine's store keeps of real
/// items: here the first by number of the items that depend on it.
function withMains(items: Item[]): Item[] {
  const main = new Map<number, number>();
  for (const i of [...items].sort((a, b) => a.number - b.number))
    for (const on of i.dependsOn) if (!main.has(on)) main.set(on, i.number);
  return items.map((i) => ({ ...i, mainDependent: main.get(i.number) ?? null }));
}

/// Made-up names of more projects, for looking at the console with many (`?fixtures&projects=12`).
const MORE_PROJECTS = [
  'Alder',
  'Birch',
  'Cedar',
  'Dune',
  'Elm',
  'Fern',
  'Gale',
  'Heath',
  'Ivy',
  'Juniper',
  'Kelp',
  'Larch',
  'Moss',
  'Nettle',
];

/// The items of `data`, and, where `projects` asks for more than the projects they are of, the items of `wf-agents`
/// again as the items of each made-up project more, numbered a hundred apart and their works a thousand apart, up to
/// that many projects in all; each made-up project leaves some of them out, a different few each, so that no two
/// trees are alike.
function withProjects(data: Items, projects: number): Items {
  const own = data.items.filter((i) => i.project === 'wf-agents');
  const have = new Set(data.items.map((i) => i.project)).size;
  const more = MORE_PROJECTS.slice(0, Math.max(0, projects - have)).flatMap((project, k) =>
    own.filter((i) => (i.number * 7 + k * 5) % (3 + (k % 4)) !== 0).map((i): Item => {
      const n = (k + 1) * 100;
      return {
        ...structuredClone(i),
        number: i.number + n,
        project,
        dependsOn: i.dependsOn.map((d) => d + n),
        work: { ...structuredClone(i.work), number: i.work.number + (k + 1) * 1000, item: i.number + n },
      };
    }),
  );
  return { items: withMains([...data.items, ...more]) };
}

/// The questions put to the owner, by the item whose work they are of: one the work waits for at its cell, and one it
/// went on past, still to confirm.
const QUESTIONS: Record<number, Question[]> = {
  1: [
    {
      name: 'stale-runs',
      cell: 'research',
      version: 2,
      engine: false,
      waits: true,
      withdrawn: null,
      ask: 'Should a stale run be abandoned at once or kept a day?',
      options: [
        { does: 'Abandon it at once', follows: 'Its round is stopped and its cell runs again' },
        { does: 'Keep it a day', follows: 'It is abandoned the next day, unless it goes on' },
      ],
      recommends: 1,
      answer: null,
    },
    {
      name: 'stale-limit',
      cell: 'research',
      version: 1,
      engine: false,
      waits: false,
      withdrawn: null,
      ask: 'How long may a run rest before it is stale?',
      options: [
        { does: 'An hour', follows: 'Most runs that rest longer were lost' },
        { does: 'A day', follows: 'A run waiting for a person is left alone overnight' },
      ],
      recommends: 2,
      answer: null,
    },
  ],
};

/// How many of `questions` stand unanswered and hold the work at nothing that `waits` lists, as the engine counts a
/// work's questions the owner may answer ahead (`Summary.ahead`).
function aheadOf(questions: Question[], waits: Wait[]): number {
  const open = (q: Question) => q.withdrawn === null && q.ask !== null && q.version !== null && q.answer === null;
  return questions.filter((q) => open(q) && !waits.some((w) => w.key === `answer-${q.name}`)).length;
}

/// Why the made-up items that were cancelled were cancelled, by the item, as whoever cancelled each said it; a cancelled
/// item not here was cancelled with no reason given.
const CANCEL_REASONS: Record<number, string> = {
  16: "Not needed: the flow's compiler already names the tests a precondition reads.",
  22: 'The measurement of #23 showed the tree fast enough as it is.',
  34: 'Joined into #33, which lists the cancelled items apart.',
};

/// A made-up item as it was added, as it stands, its record holding no change of it.
const firstOf = (item: Item): ItemHistory => ({
  first: { title: item.title, level: item.level, dependsOn: item.dependsOn },
  changes: [],
});

/// A work as its page gives it: the details the console does not read are left empty, and its records hold only its
/// cancel, where its item was cancelled, with the reason `why` where one was given.
function pageOf(
  item: Item,
  summary: Summary,
  questions: Record<number, Question[]>,
  why: string | null = null,
): WorkPage {
  const cells: CellDetail[] = FLOW.cells.map((c) => ({
    cell: c.id,
    needs: [],
    inputs: c.watches.flatMap((w) => w.blocks).map((block) => ({ block, current: null, changed: false })),
  }));
  const steps: Step[] =
    summary.now.kind === 'cancelled' ? [{ kind: 'cancelled', at: 1, time: summary.now.time ?? item.added, why }] : [];
  return {
    summary,
    title: item.title,
    level: item.level,
    project: item.project,
    record: recordPartOf({ added: item.added, history: firstOf(item) }, steps).entries,
    dependencies: { on: [], by: [] },
    outline: outlineOf(FLOW),
    flow: FLOW,
    cells,
    blocks: [],
    steps,
    questions: questions[item.number] ?? [],
  };
}

/// The made-up items as a source the console reads: what the owner does changes them, and the console is told.
export function fixtureSource(start = Date.now(), projects = 1, states = false): Source {
  const made = withProjects(fixtureItems(start), projects);
  const stated = states
    ? stateItems(start)
    : {
        items: [],
        talks: new Map<number, TalkSaid[]>(),
        questions: new Map<number, Question[]>(),
        cancels: new Map<number, string>(),
      };
  const data = states ? { items: withMains([...made.items, ...stated.items]) } : made;
  // Why each item cancelled with a reason was cancelled, by the item; a cancel the owner makes here keeps its reason too.
  const cancels = new Map<number, string>([
    ...Object.entries(CANCEL_REASONS).map(([n, why]): [number, string] => [Number(n), why]),
    ...stated.cancels,
  ]);
  // What was said in each item's talk, by the item; what the owner says from the page is kept here too.
  const talks = stated.talks;
  const itemFound = (item: number) => {
    const found = data.items.find((i) => i.number === item);
    if (found !== undefined) return found;
    throw new Error(`There is no item ${itemName(item)}.`);
  };
  // The page asked for of an item's talk, each message answered where the other side has said something since, having
  // read it, as the engine gives it.
  const talkPage = (item: number, asked?: TalkAsked): TalkPage => {
    const found = itemFound(item);
    // default: an item nothing was said of has a talk of no message.
    const said = talks.get(item) ?? [];
    return talkPageOf(talkOf(item, found.title, found.project, said), asked);
  };
  // The projects named: those of the items, and with more than one asked, one more that has no item yet.
  const named = [...new Set(data.items.flatMap((i) => (i.project === null ? [] : [i.project])))];
  const empty = MORE_PROJECTS.find((p) => !named.includes(p));
  if (projects > 1 && empty !== undefined) named.push(empty);
  const questions: Record<number, Question[]> = {
    ...structuredClone(QUESTIONS),
    ...Object.fromEntries(stated.questions),
  };
  const listeners = new Set<(c: Changed) => void>();
  const find = (work: number) => {
    const item = data.items.find((i) => i.work.number === work);
    if (item !== undefined) return { item, summary: item.work };
    throw new Error(`There is no work ${workName(work)}`);
  };
  const told = (work: number) => {
    const c: Changed = { works: [work], items: true, copies: false, accounts: false, observations: false };
    window.setTimeout(() => listeners.forEach((on) => on(c)), 0);
  };
  const apply = (s: Summary, what: Act) => {
    const ended = s.now.kind === 'merged' || s.now.kind === 'cancelled';
    switch (what.kind) {
      case 'answer': {
        // The answer is kept; a question the work waited for at its cell holds it no more, and the cell runs.
        const q = (questions[s.item] ?? []).find((x) => x.name === what.question && x.version === what.version);
        if (q === undefined) throw new Error(`There is no question ${what.question} of version ${what.version}`);
        q.answer = { option: what.option, at: Date.now(), why: null, wrote: null };
        s.waits = (s.waits ?? []).filter((w) => w.key !== `answer-${q.name}`);
        if (s.now.kind === 'waits' && s.now.on.some((w) => w.kind === 'answer' && w.question === q.name))
          s.now = { kind: 'next', cell: q.cell };
        return;
      }
      case 'pause':
        if (ended) throw new Error('The work has ended');
        s.paused = 'owner';
        if (s.now.kind !== 'round') {
          const now = s.now;
          const at = now.kind === 'next' ? now.cell : 'at' in now && typeof now.at === 'string' ? now.at : ORDER[0];
          // A work paused before any round of it has begun is not started.
          s.now = { kind: 'paused', ran: s.from != null, at, by: 'owner', why: null };
        }
        return;
      case 'resume': {
        if (ended) throw new Error('The work has ended');
        s.paused = null;
        s.waits = (s.waits ?? []).filter((w) => w.ends.kind !== 'resume');
        // A cell whose last round failed has that round again: its run is at rest until it begins.
        s.cells = s.cells.map((c) => (c.state === 'failed' ? { ...c, state: 'resting' } : c));
        const at = s.cells.find((c) => c.state !== 'done' && c.state !== 'skipped')?.cell ?? ORDER[0];
        if (s.now.kind === 'paused') s.now = { kind: 'next', cell: at };
        return;
      }
      case 'cancel':
        if (ended) throw new Error('The work has ended');
        s.now = { kind: 'cancelled', time: Date.now() };
        if (what.why != null && what.why.trim() !== '') cancels.set(s.item, what.why);
        else cancels.delete(s.item);
        return;
      case 'write':
        if (!FLOW.blocks.some((b) => b.name === what.block && b.writtenBy.people))
          throw new Error(`People do not write ${what.block}`);
        s.waits = (s.waits ?? []).filter((w) => w.key !== `write-${what.block}`);
        return;
      // A follow, a letting go, a clear and a mark each take the work's next place, as the engine keeps them; nothing is
      // new in an item's card or unread in its conversation from its follow on, nor in one let go, nothing is new in
      // the card up to a clear, and a mark sets a message read or unread, and nothing is written to these after.
      case 'follow':
      case 'unfollow':
        s.followed = what.kind === 'follow';
        s.news = [];
        s.unreadMessages = [];
        s.seen = (s.seen ?? 0) + 1;
        return;
      case 'clear':
        if (what.upto > (s.seen ?? 0)) throw new Error(`${workName(s.number)} has no place ${what.upto}`);
        s.news = [];
        s.seen = (s.seen ?? 0) + 1;
        return;
      case 'mark': {
        if (s.followed !== true) throw new Error(`The item of ${workName(s.number)} is not followed`);
        const same = (r: Region): boolean =>
          what.of.kind === 'talk'
            ? r.kind === 'talk' && r.n === what.of.n
            : r.kind === 'reply' && r.block === what.of.block && r.at === what.of.at;
        const rest = (s.unreadMessages ?? []).filter((r) => !same(r));
        // default: a message marked unread that was not so is a reply by the place the act names, its version unknown to
        // the made-up work, which the page does not read from this list.
        s.unreadMessages = what.read
          ? rest
          : [...rest, what.of.kind === 'talk' ? { kind: 'talk', n: what.of.n } : { kind: 'reply', block: what.of.block, at: what.of.at, version: 0 }];
        s.seen = (s.seen ?? 0) + 1;
        return;
      }
      default:
        throw new Error(`The made-up items do not take ${what.kind}`);
    }
  };
  /// An act on a made-up work, after which its state is the one the engine would give it.
  const change = (s: Summary, what: Act) => {
    apply(s, what);
    s.state = stateKeyOf({ now: s.now, cells: s.cells, waits: s.waits ?? [] });
  };
  return {
    items: {
      // Each work with the questions the owner may answer ahead counted as the engine counts them, from the questions
      // as they stand now.
      loadItems: () => {
        for (const i of data.items) i.work.ahead = aheadOf(questions[i.number] ?? [], i.work.waits ?? []);
        return Promise.resolve(structuredClone(data));
      },
      changes: (onChanged) => {
        listeners.add(onChanged);
        return () => listeners.delete(onChanged);
      },
    },
    loadWork: (work) => {
      try {
        const { item, summary } = find(work);
        // default: an item cancelled with no reason given has none.
        return Promise.resolve(structuredClone(pageOf(item, summary, questions, cancels.get(item.number) ?? null)));
      } catch (e) {
        return Promise.reject(e instanceof Error ? e : new Error(String(e)));
      }
    },
    // The made-up works have no block with a version.
    loadVersion: (work, block, number) =>
      Promise.reject(new Error(`${workName(work)} has no version ${number} of ${block}.`)),
    act: (work, what) => {
      try {
        const { summary } = find(work);
        change(summary, what);
        summary.last = Date.now();
        told(work);
        return Promise.resolve(null);
      } catch (e) {
        return Promise.reject(e instanceof Error ? e : new Error(String(e)));
      }
    },
    loadTalk: (item, asked) => {
      try {
        return Promise.resolve(talkPage(item, asked));
      } catch (e) {
        return Promise.reject(e instanceof Error ? e : new Error(String(e)));
      }
    },
    // What is said is refused as the engine refuses it, and else kept as an entry of the item's work at its next place.
    // The page is the owner's, so what is said here is the owner's words, which follow an item not followed, from there
    // on, so that nothing said before them is new.
    sayInTalk: (item, said) => {
      try {
        const s = itemFound(item).work;
        const kept = talks.get(item) ?? [];
        if (said.text.trim() === '') throw new Error("A message of the item's talk says nothing.");
        if (said.after > kept.length)
          throw new Error(
            `The message says the talk was read up to message ${said.after}, and the talk holds ${kept.length}.`,
          );
        const n = kept.length + 1;
        talks.set(item, [...kept, { n, at: Date.now(), from: 'owner', to: said.to, after: said.after, text: said.text }]);
        s.talked = n;
        // default: a made-up work with no place seen yet has seen none, 0.
        s.seen = (s.seen ?? 0) + 1;
        if (s.followed !== true) {
          s.followed = true;
          s.news = [];
          s.unreadMessages = [];
          s.seen += 1;
        }
        // Owner messages read only that correspondent's earlier messages.
        // default: a fixture without unread messages has none.
        s.unreadMessages = (s.unreadMessages ?? []).filter((r) => r.kind !== 'talk' || kept[r.n - 1]?.from !== said.to);
        s.last = Date.now();
        told(s.number);
        return Promise.resolve({ n });
      } catch (e) {
        return Promise.reject(e instanceof Error ? e : new Error(String(e)));
      }
    },
    changes: (on) => {
      listeners.add(on);
      return () => listeners.delete(on);
    },
    projects: () => Promise.resolve([...named]),
  };
}
