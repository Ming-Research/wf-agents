// What the page's tests and the works page's fixtures build definitions from: cells written in short, and the flow they
// make as the interface would give it, with who writes and reads each block, and what each cell is given, worked out as
// the compiler does.

import type {
  Block,
  Cell,
  Condition,
  EveryAgent,
  Flow,
  GivenBlock,
  Group,
  InputKind,
  Limits,
  Line,
  Read,
  Test,
  TestKind,
  Watch,
} from './api';
import { namesItself } from './matrix';
import type { Outline, StateOf, Summary } from './works-api';
import { callsWaited } from './works/words';

const LIMITS: Limits = { runs: 3, returns: 2, calls: 40, leaves: 3 };

/// The outline the engine keeps of the version a flow is, as a work's page gives it: each cell with its title, line,
/// what it is given, watches and reads, and its own words where a source of the owner's words writes one of its
/// outputs; the lines, the groups and the card.
export function outlineOf(flow: Flow): Outline {
  const words = (c: Cell) => {
    const block = flow.blocks.find((b) => c.outputs.includes(b.name) && b.writtenBy.outside === 'words');
    return block === undefined ? null : { block: block.name, writes: block.writes ?? [] };
  };
  return {
    kept: true,
    cells: flow.cells.map((c) => ({
      id: c.id,
      title: c.title,
      line: c.line,
      agent: c.kind === 'agent',
      given: c.given,
      watches: c.watches,
      reads: c.reads,
      words: words(c),
    })),
    lines: flow.lines.map((l) => ({ name: l.name, cells: l.cells })),
    groups: flow.groups.map((g) => ({ name: g.name, blocks: g.blocks })),
    card: flow.card,
  };
}

/// A name a cell's file writes in `watches` or `reads`, in short: a datum by its name, or a group with its blocks.
export type Named = string | { group: string; blocks: string[] };

/// A cell written in short: the fields of a cell over it, and what its file names, in short.
export type CellIn = Omit<Partial<Cell>, 'watches' | 'reads' | 'given'> & {
  /// What its file's `watches` names, in order.
  watches?: Named[];
  /// What its file's `reads` names, in order.
  reads?: Named[];
  /// What it does when a name it watches is new (`[do]`), by the name.
  does?: Record<string, string>;
  /// The kind of each block it is given (`[kinds]`), by the block; the last version it worked from and the latest
  /// where none is said.
  kinds?: Record<string, InputKind>;
};

/// A name as the route gives it: a datum stands for itself, a group for its blocks.
function taken(n: Named): { name: string; blocks: string[] } {
  return typeof n === 'string' ? { name: n, blocks: [n] } : { name: n.group, blocks: n.blocks };
}

/// A cell of an agent in the line `builder`, told to do its part, that watches, reads and writes nothing, with these
/// fields over it. What it is given is worked out as the compiler does: an agent's cell is given what its file reads,
/// then what it watches, each block once, in the kind its `kinds` says; an engine's cell is given nothing. What every
/// agent cell is given is added by [`flowOf`].
export function cell(id: string, fields: CellIn = {}): Cell {
  const { watches = [], reads = [], does = {}, kinds = {}, ...rest } = fields;
  const kind = rest.kind ?? 'agent';
  const watched: Watch[] = watches.map((n) => ({ ...taken(n), do: does[taken(n).name] ?? null }));
  const read: Read[] = reads.map(taken);
  const given: GivenBlock[] = [];
  if (kind === 'agent') {
    for (const [list, names] of [
      ['reads', read],
      ['watches', watched],
    ] as const) {
      for (const block of names.flatMap((n) => n.blocks)) {
        if (!given.some((g) => g.block === block)) {
          given.push({ block, kind: kinds[block] ?? 'lastAndLatest', list });
        }
      }
    }
  }
  return {
    id,
    title: id,
    kind,
    line: 'builder',
    task: `Do the part of ${id}.`,
    taskFile: null,
    act: null,
    effort: 'high',
    takesMain: false,
    takesTurn: false,
    tools: [],
    when: [],
    requires: [],
    outputs: [],
    mustWrite: [],
    limits: LIMITS,
    ...rest,
    watches: watched,
    reads: read,
    given,
  };
}

/// The blocks a cell's own file names, in what it watches and what it reads.
export function named(c: Cell): string[] {
  return [...new Set([...c.watches, ...c.reads].flatMap((n) => n.blocks))];
}

/// What `[every_agent]` names, in short: each name it reads, with the data it stands for, and the kind of each, by the
/// name.
export function everyAgent(fields: { reads?: [string, string[]][]; kinds?: Record<string, InputKind> }): EveryAgent {
  const { reads = [], kinds = {} } = fields;
  return {
    reads: reads.map(([name, blocks]) => ({ name, blocks })),
    kinds,
  };
}

/// What a flow with no `[every_agent]` names.
export const NO_EVERY_AGENT: EveryAgent = { reads: [], kinds: {} };

/// Keys of a cell's `when` or `requires`, each one of these named tests.
export function tested(...tests: Test[]): Condition[] {
  return tests.map((test) => ({ on: 'test', test }));
}

/// A named test of these blocks, in a file of its own.
export function test(name: string, words: string, kind: TestKind, reads: string[], is: string | null = 'yes'): Test {
  return { name, words, file: `tests/${name}.toml`, kind, reads, is };
}

/// What a block is besides who of the cells and the tests writes and reads it; `outside` names the source outside
/// the work that writes it.
export type Declared = Partial<{
  values: string[];
  default: string;
  people: boolean;
  note: boolean;
  outside: string;
  shown: boolean;
  what: string;
}>;

/// The flow of these cells in this order, with these blocks, and the named tests the cells use; each line in a file of
/// its own, with what `lines` writes of it; the flow's tools those its cells may ask for, and its groups those its
/// cells name; and what `[every_agent]` names, which every agent cell is given first, each block its own file does
/// not name by the block's own name (a group it names does not make the group's blocks its own, as the compiler has
/// it), by the block's name, in the kind `[every_agent]` gives the name that stands for it.
export function flowOf(
  listed: Cell[],
  blocks: Record<string, Declared>,
  name = 'small',
  lines: Record<string, Partial<Line>> = {},
  every: EveryAgent = NO_EVERY_AGENT,
): Flow {
  const cells = listed.map((c): Cell => {
    if (c.kind !== 'agent') return c;
    const own = [...c.watches, ...c.reads].map((n) => n.name);
    const alike: GivenBlock[] = [];
    const fresh = (blocks: string[]) => blocks.filter((b) => !own.includes(b) && !alike.some((g) => g.block === b));
    for (const n of every.reads) {
      for (const block of fresh(n.blocks)) {
        alike.push({ block, kind: every.kinds[n.name] ?? 'lastAndLatest', list: 'every_agent' });
      }
    }
    const rest = c.given.filter((g) => !alike.some((a) => a.block === g.block));
    return { ...c, given: [...alike, ...rest] };
  });
  const keys = (c: Cell) => [...c.when, ...c.requires];
  const used = cells.flatMap((c) => keys(c).flatMap((k) => (k.on === 'test' ? [k.test] : [])));
  const tests = [...new Map(used.map((t) => [t.name, t])).values()].sort((a, b) => (a.name < b.name ? -1 : 1));
  const takes = (c: Cell, b: string) => c.given.some((g) => g.block === b) || c.watches.some((w) => w.blocks.includes(b));
  const all: Block[] = Object.keys(blocks)
    .sort()
    .map((b) => ({
      name: b,
      values: blocks[b].values ?? null,
      default: blocks[b].default ?? null,
      what: blocks[b].what ?? null,
      writtenBy: {
        cells: cells.filter((c) => c.outputs.includes(b)).map((c) => c.id),
        people: blocks[b].people ?? false,
        note: blocks[b].note ?? false,
        outside: blocks[b].outside ?? null,
      },
      readBy: {
        cells: cells.filter((c) => takes(c, b)).map((c) => c.id),
        conditions: cells.filter((c) => keys(c).some((k) => k.on === 'block' && k.block === b)).map((c) => c.id),
        tests: tests.filter((t) => t.reads.includes(b)).map((t) => t.name),
        shown: blocks[b].shown ?? false,
      },
    }));
  const declared = [...new Set(cells.flatMap((c) => (c.line ? [c.line] : [])))].sort().map(
    (l): Line => ({
      name: l,
      cells: cells.filter((c) => c.line === l).map((c) => c.id),
      levelsAbove: 0,
      file: `lines/${l}.toml`,
      readsOnly: false,
      rules: [],
      ...lines[l],
    }),
  );
  const tools = [...new Set(cells.flatMap((c) => c.tools))];
  const groups: Group[] = [];
  for (const n of cells.flatMap((c) => [...c.watches, ...c.reads])) {
    if (!namesItself(n) && !groups.some((g) => g.name === n.name)) groups.push({ name: n.name, blocks: n.blocks });
  }
  return {
    name,
    limits: LIMITS,
    lines: declared,
    tests,
    tools,
    groups,
    card: [],
    everyAgent: every,
    cells,
    blocks: all,
  };
}

/// The small flow of `crates/web/tests/flows/small`: a plan a review can send back, a design when the review asks for
/// one, answers to comments, a check with the latest main and the merge.
export function small(): Flow {
  return flowOf(
    [
      cell('plan', {
        title: 'Plan',
        task: 'Write the plan from the request.\nSay what it leaves out.',
        watches: ['request', 'opinions'],
        outputs: ['plan'],
      }),
      cell('judge', {
        title: 'Judge the plan',
        line: 'review',
        task: 'Judge the plan, and say whether it needs a design.',
        watches: ['plan'],
        outputs: ['needs_design', 'opinions'],
      }),
      cell('design', {
        title: 'Design',
        task: 'Design what the plan asks for.',
        when: [{ on: 'block', block: 'needs_design', value: 'yes' }],
        watches: ['plan'],
        outputs: ['design'],
      }),
      cell('answer', {
        title: 'Answer comments',
        task: 'Answer the comments on the plan.',
        when: tested(test('has_comment', 'The item has a comment', 'any', ['commented'])),
        requires: tested(test('plan_confirmed', 'The owner confirmed the plan', 'all', ['confirmed'])),
        watches: ['comments', 'plan'],
        outputs: ['reply'],
        limits: { ...LIMITS, runs: 5 },
      }),
      cell('check', {
        title: 'Check with the latest main',
        kind: 'engine',
        line: null,
        task: null,
        act: 'check',
        watches: ['main', 'design'],
        outputs: ['ci'],
      }),
      cell('merge', {
        title: 'Merge',
        kind: 'engine',
        line: null,
        task: null,
        act: 'merge',
        requires: tested(test('may_merge', 'The work may merge', 'none', ['ci'], 'red')),
        watches: ['ci'],
      }),
    ],
    {
      request: { people: true },
      plan: {},
      opinions: { people: true },
      needs_design: { values: ['yes', 'no'] },
      design: {},
      comments: { people: true },
      reply: { shown: true },
      main: { outside: 'main' },
      ci: { values: ['green', 'red'] },
      commented: { values: ['yes', 'no'], people: true },
      confirmed: { values: ['yes', 'no'], people: true },
    },
  );
}

/// The state the engine gives a work that does `now`, waits on the owner for `waits` and has these `cells`: made-up and
/// test data stand in for the engine, which works the key out once (`State::of`, tested there) and which the page only
/// reads (`stateOf`).
export function stateKeyOf(s: Pick<Summary, 'now' | 'cells' | 'waits'>): StateOf {
  if ((s.waits ?? []).length > 0) return 'owner';
  const now = s.now;
  switch (now.kind) {
    case 'round':
      return callsWaited(s).length > 0 ? 'calling' : 'running';
    case 'next':
      return 'running';
    case 'waits':
      if (callsWaited(s).length > 0) return 'calling';
      if (now.on.length > 0 && now.on.every((w) => w.kind === 'items')) return 'items';
      return now.on.length > 0 && now.on.every((w) => w.kind === 'new') ? 'idle' : 'waiting';
    case 'paused':
      return now.ran ? 'paused' : 'notStarted';
    case 'onHold':
      return 'onHold';
    case 'outOfScope':
      return 'outOfScope';
    case 'fault':
    case 'stalled':
      return 'stuck';
    case 'broken':
      return 'broken';
    case 'merged':
      return 'merged';
    case 'completed':
      return 'completed';
    case 'cancelled':
      return 'cancelled';
  }
}

/// A summary's parts that the state is worked out from, with the state the engine would give them, of the item they
/// name, or else of item #0, which no hold of a made-up state names.
export const keyed = <T extends Pick<Summary, 'now' | 'cells' | 'waits'> & Partial<Pick<Summary, 'item'>>>(
  s: T,
): T & { state: StateOf; item: number } => ({
  item: 0,
  ...s,
  state: stateKeyOf(s),
});
