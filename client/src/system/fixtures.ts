// The system and the settings to look at their views by before the interface serves them, opened with `?fixtures`
// in the page's address (api.ts), and for the tests. The system is worked out from the works' fixtures, so that the two
// views agree: what each work spent, the one merged, the one cancelled, a round failed of the work the engine paused,
// and rounds sent back of two works. What was spent by cell, by model and by project is split from what the works spent
// in all; the projects are those the works' fixtures name, then made-up ones, as many as the address asks for, else
// three and the items of none.
// The settings are a file like the sample's, with a value the engine runs at another and a table left out, and four
// projects, each in a state the engine may hold it in.

import { fixtureItems, fixtureProjects as worksProjects } from '../works/fixtures';
import type { Line, Spent } from '../works-api';
import type {
  AccountsPage,
  AccountUsage,
  Figure,
  Going,
  Load,
  ProgramModels,
  ProjectSettings,
  SettingsKey,
  SettingsPage,
  SettingsTable,
  Occupancy,
  Recorded,
  System,
  Week,
  WorksSpent,
} from './api';
import { joined, type SectionId, sectionOf } from './settings/model';
import { wholeOf } from './standing';

const nothing = (): Spent => ({
  usdMicros: 0,
  inputTokens: 0,
  cacheWrittenTokens: 0,
  unsplitTokens: 0,
  cachedTokens: 0,
  outputTokens: 0,
  workingMs: 0,
  rounds: 0,
});

const add = (a: Spent, b: Spent): Spent => ({
  usdMicros: a.usdMicros + b.usdMicros,
  inputTokens: a.inputTokens + b.inputTokens,
  cacheWrittenTokens: a.cacheWrittenTokens + b.cacheWrittenTokens,
  unsplitTokens: a.unsplitTokens + b.unsplitTokens,
  cachedTokens: a.cachedTokens + b.cachedTokens,
  outputTokens: a.outputTokens + b.outputTokens,
  workingMs: a.workingMs + b.workingMs,
  rounds: a.rounds + b.rounds,
});

/// A part of what was spent, as a cell's, a model's or a project's share of it.
const part = (spent: Spent, share: number): Spent => ({
  usdMicros: Math.round(spent.usdMicros * share),
  inputTokens: Math.round(spent.inputTokens * share),
  cacheWrittenTokens: Math.round(spent.cacheWrittenTokens * share),
  unsplitTokens: Math.round(spent.unsplitTokens * share),
  cachedTokens: Math.round(spent.cachedTokens * share),
  outputTokens: Math.round(spent.outputTokens * share),
  workingMs: Math.round(spent.workingMs * share),
  rounds: Math.round(spent.rounds * share),
});

/// What is left of what was spent once a part of it is taken.
const less = (spent: Spent, taken: Spent): Spent => ({
  usdMicros: spent.usdMicros - taken.usdMicros,
  inputTokens: spent.inputTokens - taken.inputTokens,
  cacheWrittenTokens: spent.cacheWrittenTokens - taken.cacheWrittenTokens,
  unsplitTokens: spent.unsplitTokens - taken.unsplitTokens,
  cachedTokens: spent.cachedTokens - taken.cachedTokens,
  outputTokens: spent.outputTokens - taken.outputTokens,
  workingMs: spent.workingMs - taken.workingMs,
  rounds: spent.rounds - taken.rounds,
});

/// What was spent, split by these weights into parts that add up to it: each part is what the weights up to its end
/// take, less what those before it take.
function split(spent: Spent, weights: number[]): Spent[] {
  const total = weights.reduce((sum, w) => sum + w, 0);
  let before = 0;
  return weights.map((w) => {
    const from = part(spent, before / total);
    before += w;
    return less(part(spent, before / total), from);
  });
}

/// What was spent, by the projects the works' fixtures name, as many as `projects` asks for, the costliest first; where
/// no count is given, by as many as they name by default and, the least, the items of none.
function byProject(spent: Spent, projects: number | null): System['byProject'] {
  const named = worksProjects(projects ?? undefined).names;
  const all: (string | null)[] = projects === null ? [...named, null] : named;
  const parts = split(spent, all.map((project, n) => (project === null ? 0.05 : 1 / (n + 1))));
  return all
    .map((project, n) => ({ project, spent: parts[n] }))
    .sort((a, b) => b.spent.usdMicros - a.spent.usdMicros);
}

/// The span with what the engine works out of its long lists as wholes ([`wholeOf`]), as a test that changes a list of
/// a made-up span gives it.
export function withWhole(span: Omit<System, 'whole'>): System {
  return { ...span, whole: wholeOf(span) };
}

/// How the system went over these weeks, worked out from the works' fixtures, its spending split between as many
/// projects as `projects` asks for.
export function fixtureSystem(starts: number[], projects: number | null = null): System {
  const now = Date.now();
  const from = starts[0] ?? null;
  const items = fixtureItems().items;
  const spent = items.reduce((sum, i) => add(sum, i.work.spent), nothing());
  const merged = items.filter((i) => i.work.now.kind === 'merged');
  const cancelled = items.filter((i) => i.work.now.kind === 'cancelled');
  const stopped = items.find((i) => i.work.now.kind === 'paused' && i.work.now.by === 'engine');
  // Rounds sent back of the first two works that ran: the first's implement twice and its review once, the latest
  // still under way; the second's plan once.
  const ran = items.filter((i) => i.work.spent.rounds > 0).slice(0, 2);
  const sentBack: System['sentBack'] = ran.flatMap((i, n) => {
    const back = (cell: string, round: number, ago: number, usd: number | null, keys: string[]) => ({
      work: i.work.number,
      item: i.number,
      cell,
      run: ['plan', 'implement', 'review'].indexOf(cell) + 2,
      round,
      began: now - ago,
      spent: usd === null ? null : { ...nothing(), usdMicros: usd, workingMs: 90_000, rounds: 1 },
      unmet: keys.map((key) => ({ key, values: [{ name: 'block', value: cell === 'plan' ? 'plan' : 'code' }] })),
    });
    return n === 0
      ? [
          back('implement', 3, 600_000, null, ['not_handed_in']),
          back('implement', 2, 3_600_000, 820_000, ['not_handed_in', 'written_twice']),
          back('review', 2, 7_200_000, 410_000, ['no_point']),
        ]
      : [back('plan', 2, 5_400_000, 260_000, ['not_a_choice'])];
  });
  sentBack.sort((a, b) => b.began - a.began);
  const weeks = starts.length;
  const occupancy = (taking: number, running: number): Occupancy => ({
    takingAvg: taking,
    takingPeak: 3,
    runningAvg: running,
    runningPeak: 4,
    slots: 3,
    recorded: true,
  });
  const week = (n: number): Week => ({
    start: starts[n],
    spent: n === weeks - 1 ? spent : nothing(),
    merged: n === weeks - 1 ? merged.length : 0,
    cancelled: n === weeks - 1 ? cancelled.length : 0,
    added: n === weeks - 1 ? items.length : 0,
    sentBack: n === weeks - 1 ? sentBack.length : 0,
    failed: n === weeks - 1 && stopped ? 1 : 0,
    outsideMain: 0,
    unreachable: 0,
    waited: {
      totalMs: n === weeks - 1 ? [7_200_000, 1_800_000, 900_000, 600_000, 3_600_000] : [0, 0, 0, 0, 0],
      ciMs: n === weeks - 1 ? 1_500_000 : 0,
      occupancy: n === weeks - 1 ? occupancy(2400, 2900) : occupancy(0, 0),
    },
  });
  return withWhole({
    now,
    from,
    spent,
    weeks: Array.from({ length: weeks }, (_, n) => week(n)).reverse(),
    byProject: byProject(spent, projects),
    byCell: [
      { flow: 'engineer', cell: 'implement', spent: part(spent, 0.5) },
      { flow: 'engineer', cell: 'review', spent: part(spent, 0.3) },
      { flow: 'engineer', cell: 'plan', spent: part(spent, 0.2) },
    ],
    byModel: [
      { on: { kind: 'model', model: 'claude-sonnet-5-5' }, spent: part(spent, 0.8) },
      { on: { kind: 'model', model: 'claude-opus-5-5' }, spent: part(spent, 0.2) },
      { on: { kind: 'act' }, spent: part(spent, 0) },
    ],
    byLevel: [
      { level: '1', spent: part(spent, 0.2) },
      { level: '2', spent: part(spent, 0.6) },
      { level: '3', spent: part(spent, 0.2) },
    ],
    byWork: items
      .filter((i) => i.work.spent.rounds > 0)
      .map((i) => ({ work: i.work.number, item: i.number, spent: i.work.spent }))
      .sort((a, b) => b.spent.usdMicros - a.spent.usdMicros),
    merged: merged.map((i) => ({
      work: i.work.number,
      item: i.number,
      at: i.work.last ?? now,
      from: i.work.from ?? null,
      spent: i.work.spent,
    })),
    cancelled: cancelled.map((i) => ({
      work: i.work.number,
      item: i.number,
      at: i.work.last ?? now,
      why: 'The chart is drawn another way.',
    })),
    added: items.map((i) => ({ work: i.work.number, item: i.number, at: i.added })).sort((a, b) => b.at - a.at),
    sentBack,
    failed: stopped
      ? [
          {
            work: stopped.work.number,
            item: stopped.number,
            cell: 'implement',
            run: 4,
            round: 2,
            ended: stopped.work.last ?? now,
            failure: 'other',
            why: "The agent's program could not start.",
            spent: nothing(),
          },
        ]
      : [],
    leftBehind: [],
    past: [],
    underWay: [],
    waited: {
      by: [
        { reason: 'owner', stops: 6, totalMs: 7_200_000, medianMs: 1_200_000, longestMs: 3_000_000 },
        { reason: 'items', stops: 2, totalMs: 1_800_000, medianMs: 900_000, longestMs: 1_200_000 },
        { reason: 'slot', stops: 9, totalMs: 900_000, medianMs: 60_000, longestMs: 300_000 },
        { reason: 'turn', stops: 1, totalMs: 600_000, medianMs: 600_000, longestMs: 600_000 },
        { reason: 'paused', stops: 3, totalMs: 3_600_000, medianMs: 1_200_000, longestMs: 2_400_000 },
      ],
      unseparated: { stops: 4, totalMs: 1_200_000, medianMs: 300_000, longestMs: 600_000 },
      ci: {
        stops: 5,
        totalMs: 1_500_000,
        medianMs: 240_000,
        longestMs: 540_000,
        jobs: 12,
        queuedMedianMs: 20_000,
        queuedLongestMs: 180_000,
      },
      occupancy: occupancy(2400, 2900),
      uncounted: 1,
    },
    load: fixtureLoad(now, occupancy),
  });
}

/// The engine's load over three days ending now: the latest two sampled, the one before it not, as a day before the
/// engine kept samples is; and three routes asked of, one of them slow and failing now and then.
function fixtureLoad(now: number, occupancy: (taking: number, running: number) => Occupancy): Load {
  const recorded = (minutes: number, requests: number, failures: number, totalMs: number): Recorded => ({
    minutes,
    spanMs: minutes * 60_000,
    requests,
    failures,
    aborted: failures > 0 ? 1 : 0,
    totalMs,
    cpuMs: minutes * 60_000 * 0.4,
    busiestCpuMilli: 1_200,
    loopBusyMs: minutes * 60_000 * 0.25,
    loopLongestMs: 3_200,
  });
  return {
    days: [
      { day: now, occupancy: occupancy(2400, 2900), recorded: recorded(600, 5_000, 2, 3_500_000) },
      { day: now - 86_400_000, occupancy: occupancy(1800, 2100), recorded: recorded(1_440, 9_000, 0, 4_500_000) },
      { day: now - 2 * 86_400_000, occupancy: occupancy(0, 0), recorded: null },
    ],
    routes: [
      { method: 'GET', route: '/api/v1/items', requests: 4_000, failures: 2, aborted: 1, totalMs: 7_000_000, maxMs: 9_800 },
      { method: 'GET', route: '/api/v1/works/{work}', requests: 9_000, failures: 0, aborted: 0, totalMs: 900_000, maxMs: 700 },
      { method: 'POST', route: '/api/v1/works/{work}/acts', requests: 1_000, failures: 0, aborted: 0, totalMs: 100_000, maxMs: 400 },
    ],
    unreadable: null,
  };
}

/// What the calls of each agent's round under way in the works' fixtures have come to so far. The works' fixtures hold one
/// round under way, which shows each case of a figure in one row: the growth over the round past its line, the growth
/// for each call within its line, and the cost with no line to judge by yet; a round with no call told yet, as any other
/// under way would be, has no figure.
export function fixtureUnderWay(): Going[] {
  const rounds = fixtureItems().items.flatMap((i) =>
    i.work.now.kind === 'round' ? [{ work: i.work.number, run: i.work.now.run, round: i.work.now.round }] : [],
  );
  const line = (value: number, samples: number): Line => ({ value, samples, scope: 'cell' });
  const figure = (value: number, on: Line | null, past: boolean): Figure => ({ value, line: on, past });
  return rounds.map(
    (round, n): Going =>
      n === 0
        ? {
            ...round,
            context: 182_400,
            added: figure(96_000, line(60_000, 12), true),
            perCall: figure(3_000, line(5_000, 12), false),
            perThousandChars: figure(1_500, line(5_000, 12), false),
            cost: figure(310_000, null, false),
          }
        : { ...round, context: null, added: null, perCall: null, perThousandChars: null, cost: null },
  );
}

/// What an agents' program of the fixtures says of the models it runs: for each program a model the file does not name,
/// and for each a model that runs at fewer efforts than the others.
export function fixtureModels(program: string): ProgramModels {
  const all = ['low', 'medium', 'high', 'xhigh', 'max'];
  const models =
    program === 'claude'
      ? [
          { name: 'claude-opus-5-6', efforts: all },
          { name: 'claude-sonnet-5-6', efforts: ['low', 'medium', 'high'] },
        ]
      : [
          { name: 'gpt-6.9-new', efforts: all },
          { name: 'gpt-6.2-sol', efforts: all },
          { name: 'gpt-6-luna', efforts: ['low', 'medium'] },
        ];
  return { program, models, saidAt: Date.UTC(2026, 10, 9, 14, 2), failed: null };
}

/// The settings page as the engine gives it: every key its table of keys lets the page change, each in the table the file
/// has it in or, where the file leaves it out, in a table left out, with the limits and the default the table gives it.
/// `claude` keeps a session in its cache 60 minutes; `codex`, which the file gives no table of, keeps none.
export function fixtureSettings(): SettingsPage {
  const name = { kind: 'name' } as const;
  const count = { kind: 'count' } as const;
  const level = { kind: 'level' } as const;
  const effort = { kind: 'effort' } as const;
  const names = { kind: 'names' } as const;
  const standard = (text: string) => ({ kind: 'value', value: text }) as const;
  return {
    file: '/data/install.toml',
    base: 'fixture',
    unreadable: null,
    levels: ['1', '2', '3'],
    raisedLines: [
      { line: 'plan_reviewer', above: 1 },
      { line: 'deep_researcher', above: 1 },
      { line: 'study', above: 1 },
    ],
    programs: [
      {
        name: 'claude',
        priced: false,
        compactRange: [100_000, 1_000_000],
        logins: false,
        cacheMinutes: 60,
      },
    ],
    efforts: ['low', 'medium', 'high', 'xhigh', 'max'],
    models: [fixtureModels('claude')],
    git: { committed: true },
    projects: fixtureProjects(),
    tables: [
      { name: 'owner', leftOut: false, keys: [setting('language', '"Chinese"', name)] },
      { name: 'engine', leftOut: false, keys: [setting('project', '"wf-agents"', { kind: 'project' })] },
      {
        name: 'commits',
        leftOut: false,
        keys: [setting('name', '"wf-agents"', name), setting('email', '"engine@example.com"', name)],
      },
      {
        name: 'github_app',
        leftOut: false,
        keys: [
          setting('app_id', '12345', count, { least: 1 }),
          setting('installation_id', '67890', count, { least: 1 }),
          setting('private_key', '"/data/app.pem"', name),
        ],
      },
      {
        name: 'agents',
        leftOut: false,
        keys: [
          { key: 'highest_level', written: null, running: null, change: level, default: { kind: 'unset' } },
          setting('env', '["HTTPS_PROXY"]', names, { default: standard('[]') }),
          setting('work_budget_usd', '5.0', { kind: 'dollars' }, { default: { kind: 'unset' } }),
          left('let_on_allowance_usd', '1.0', { kind: 'dollars' }),
        ],
      },
      { name: 'agents.subagents', leftOut: false, keys: [setting('most', '4', count, { default: standard('3') })] },
      {
        name: 'agents.levels.1',
        leftOut: false,
        keys: [setting('desc', '"Easy work"', name), setting('new_session_at', '', count, { written: null, default: { kind: 'unset' } })],
      },
      {
        name: 'agents.levels.2',
        leftOut: false,
        keys: [setting('desc', '"Work of ordinary difficulty"', name), setting('new_session_at', '', count, { written: null, default: { kind: 'unset' } })],
      },
      {
        name: 'agents.levels.3',
        leftOut: false,
        keys: [setting('desc', '"Hard work"', name), setting('new_session_at', '', count, { written: null, default: { kind: 'unset' } })],
      },
      {
        name: 'agents.programs.claude',
        leftOut: false,
        keys: [
          setting('command', '"claude"', name),
          setting('warm_minutes', '55', count, { default: standard('55') }),
        ],
      },
      {
        name: 'agents.programs.claude.compact_at',
        leftOut: false,
        keys: ['1', '2', '3'].map((l) => setting(l, '500000', count, { default: { kind: 'unset' } })),
      },
      {
        name: 'agents.programs.claude.models',
        leftOut: false,
        keys: [
          setting('1', '"claude-haiku-5-5"', name),
          setting('2', '"claude-sonnet-5-5"', name),
          setting('3', '"claude-opus-5-5"', name),
        ],
      },
      {
        name: 'agents.programs.claude.efforts',
        leftOut: false,
        keys: [setting('1', '"xhigh"', effort), setting('2', '"medium"', effort), setting('3', '"high"', effort)],
      },
      {
        name: 'items',
        leftOut: false,
        keys: [
          setting('default_level', '"2"', level, { atMost: 'items.highest_level' }),
          setting('root_level', '"3"', level, { atMost: 'items.highest_level' }),
          setting('highest_level', '"3"', level, { default: { kind: 'unset' } }),
          setting('title_max', '20', count),
          setting('children_warn', '10', count, { atMost: 'items.children_max' }),
          setting('children_max', '15', count),
        ],
      },
      {
        name: 'wait',
        leftOut: false,
        keys: [
          setting('turn_minutes', '30', count, { default: standard('30') }),
          left('queued_minutes', '20', count),
          left('machine_minutes', '45', count),
        ],
      },
      { name: 'machines', leftOut: true, keys: [left('engine_only', '[]', names)] },
      {
        name: 'backup',
        leftOut: false,
        keys: [
          setting('repository', '"/backups/wf-agents.git"', name),
          left('keep', '20', count, { least: 1 }),
          left('gh', '"gh"', name),
        ],
      },
    ],
  };
}

/// What a page of the settings keeps of the fixture: the keys of these sections, and the keys named (a name ending in a dot
/// stands for every key under it), and of the projects only those named. `programs` keeps the agents' programs the Levels
/// and Others sections draw their tables of.
export interface SettingsSlice {
  sections: SectionId[];
  keys?: string[];
  projects?: string[];
  programs?: boolean;
}

/// The settings page of [`fixtureSettings`], or of the page given, cut to a slice, for a test that looks at one part of
/// the page: the rest takes most of the time of drawing and typing in such a test and none of what it asserts. A key stays
/// in the table the file has it in, and a table with no key left is dropped, so what remains is a page the engine could give.
export function fixtureSettingsOf(slice: SettingsSlice, page: SettingsPage = fixtureSettings()): SettingsPage {
  const kept = (key: string) =>
    slice.sections.includes(sectionOf(key)) ||
    (slice.keys ?? []).some((k) => (k.endsWith('.') ? key.startsWith(k) : key === k));
  const keep = (tables: SettingsTable[]) =>
    tables.map((t) => ({ ...t, keys: t.keys.filter((k) => kept(joined(t.name, k.key))) })).filter((t) => t.keys.length > 0);
  return {
    ...page,
    programs: slice.programs === true ? page.programs : [],
    projects: page.projects
      .filter((p) => (slice.projects ?? []).includes(p.name))
      .map((p) => ({ ...p, tables: keep(p.tables) })),
    tables: keep(page.tables),
  };
}

/// The settings page with the file's `owner` table alone and no project, for a test that looks at the accounts' rows and the
/// bar at the foot: the rest of the page takes most of the time of drawing and typing in such a test and none of what it asserts.
export const fixtureSettingsOfAccounts = (): SettingsPage => fixtureSettingsOf({ sections: [], keys: ['owner.'] });

/// The settings with a second agents' program, `codex`, which reports no cost of its rounds: the file gives a model, an effort, the
/// context to compact at and a model's prices for each level, and no account of it is among the fixture's accounts.
export function fixtureSettingsWithCodex(): SettingsPage {
  const page = fixtureSettings();
  const name = { kind: 'name' } as const;
  const count = { kind: 'count' } as const;
  const price = { kind: 'price' } as const;
  const models = ['gpt-6-luna', 'gpt-6.1-terra', 'gpt-6.2-sol'];
  const prices = [
    ['0.10', '0.01', '0.50'],
    ['1.00', '0.05', '5.00'],
    ['2.0', '0.1', '10'],
  ];
  page.models.push(fixtureModels('codex'));
  page.programs.push({
    name: 'codex',
    priced: true,
    compactRange: [50_000, 1_000_000],
    logins: false,
    cacheMinutes: null,
  });
  page.tables.push(
    { name: 'agents.programs.codex', leftOut: false, keys: [setting('command', '"codex"', name)] },
    {
      name: 'agents.programs.codex.models',
      leftOut: false,
      keys: models.map((m, i) => setting(String(i + 1), `"${m}"`, name)),
    },
    {
      name: 'agents.programs.codex.efforts',
      leftOut: false,
      keys: ['low', 'medium', 'xhigh'].map((e, i) => setting(String(i + 1), `"${e}"`, { kind: 'effort' })),
    },
    {
      name: 'agents.programs.codex.compact_at',
      leftOut: true,
      keys: models.map((_, i) => setting(String(i + 1), '', count, { written: null, default: { kind: 'unset' } })),
    },
    ...models.map((m, i) => ({
      name: `agents.programs.codex.prices.${/^[A-Za-z0-9_-]+$/.test(m) ? m : JSON.stringify(m)}`,
      leftOut: false,
      keys: ['input', 'cached', 'output'].map((p, n) => setting(p, prices[i][n], price)),
    })),
  );
  return page;
}

/// The page with Codex, an agents' program the engine registers that reports no cost, of which the file has no table: its
/// command, and the model, the effort and the context of each level, are keys the file leaves out, which nothing gives a value.
export function fixtureSettingsWithUnwrittenCodex(): SettingsPage {
  const page = fixtureSettings();
  const absent = (name: string, change: NonNullable<SettingsKey['change']>): SettingsKey => ({
    key: name,
    written: null,
    running: null,
    change,
  });
  page.models.push(fixtureModels('codex'));
  page.programs.push({ name: 'codex', priced: true, compactRange: [50_000, 1_000_000], logins: false, cacheMinutes: null });
  page.tables.push(
    { name: 'agents.programs.codex', leftOut: true, keys: [absent('command', { kind: 'name' })] },
    {
      name: 'agents.programs.codex.models',
      leftOut: true,
      keys: page.levels.map((level) => absent(level, { kind: 'name' })),
    },
    {
      name: 'agents.programs.codex.efforts',
      leftOut: true,
      keys: page.levels.map((level) => absent(level, { kind: 'effort' })),
    },
    {
      name: 'agents.programs.codex.compact_at',
      leftOut: true,
      keys: page.levels.map((level) => ({ ...absent(level, { kind: 'count' }), default: { kind: 'unset' as const } })),
    },
  );
  return page;
}

/// The projects: `wf-agents`, hosted on GitHub, whose checkout has its main branch and which runs its checks on two
/// machines; `site`, hosted in its own repository, which runs them on a third; `notes`, which the engine holds, its
/// declaration not on its main, and whose checkout is not found; and `drafts`, added to the file after the engine
/// started, which the engine runs with none of.
export function fixtureProjects(): ProjectSettings[] {
  const standard = (text: string) => ({ kind: 'value', value: text }) as const;
  // The keys the file alone changes: the page lists them as the file writes them and gives no box for them.
  const allowed = () => key('allowed_config', '[]');
  const github = (project: string, runners: string, running: string | null = null): SettingsTable => ({
    name: `projects.${project}.github`,
    leftOut: false,
    keys: [
      { ...setting('repository', `"owner/${project}"`, { kind: 'name' }), running },
      key('remote', '"origin"'),
      key('start_minutes', '30'),
      key('gh', '"gh"'),
      { ...setting('runners', runners, { kind: 'names' }, { default: standard('["github"]') }), running },
    ],
  });
  return [
    {
      name: 'wf-agents',
      tables: [
        {
          name: 'projects.wf-agents',
          leftOut: false,
          keys: [
            setting('repo', '"/path/to/wf-agents"', { kind: 'name' }),
            setting('main', '"main"', { kind: 'name' }),
            slots('3', '2'),
            allowed(),
          ],
        },
        github('wf-agents', '["github", "14900k"]'),
      ],
      checkout: { found: true },
    },
    {
      name: 'site',
      tables: [
        {
          name: 'projects.site',
          leftOut: false,
          keys: [
            setting('repo', '"/path/to/site"', { kind: 'name' }),
            setting('main', '"trunk"', { kind: 'name' }),
            slots('1', null),
            allowed(),
          ],
        },
        github('site', '["github", "nuc"]'),
      ],
      checkout: { found: true },
    },
    {
      name: 'notes',
      tables: [
        {
          name: 'projects.notes',
          leftOut: false,
          keys: [
            setting('repo', '"/path/to/notes"', { kind: 'name' }),
            setting('main', '"main"', { kind: 'name' }),
            slots('1', null),
            allowed(),
          ],
        },
        github('notes', '["github"]'),
      ],
      checkout: {
        found: false,
        why: 'git rev-parse --verify --quiet refs/heads/main^{commit}: fatal: not a git repository',
      },
      held:
        "refs/heads/main:wf-agents.toml, the project's declaration on main where works branch from, cannot be read: " +
        "fatal: path 'wf-agents.toml' does not exist in 'refs/heads/main'",
    },
    {
      name: 'drafts',
      tables: [
        {
          name: 'projects.drafts',
          leftOut: false,
          keys: [
            { ...setting('repo', '"/path/to/drafts"', { kind: 'name' }), running: 'none' },
            { ...setting('main', '"main"', { kind: 'name' }), running: 'none' },
            slots('1', 'none'),
          ],
        },
        github('drafts', '["github"]', 'none'),
      ],
      checkout: { found: true },
    },
  ];
}

/// What the works that ended a round lately spent in all their lives.
export function fixtureWorksSpent(): WorksSpent {
  return {
    works: 38,
    medianUsdMicros: 18_000_000,
    ninthDecileUsdMicros: 95_000_000,
    mostUsdMicros: 513_000_000,
    unpricedWorks: 0,
  };
}

function key(
  name: string,
  written: string,
  running: string | null = null,
  change: SettingsKey['change'] = null,
): SettingsKey {
  return { key: name, written, running, change };
}

/// A key the page changes that the file writes.
function setting(name: string, written: string, change: NonNullable<SettingsKey['change']>, more: Partial<SettingsKey> = {}): SettingsKey {
  return { key: name, written, running: null, change, ...more };
}

/// A key the page changes that the file leaves out, which the engine runs with its own value `value`, as TOML writes it.
function left(name: string, value: string, change: NonNullable<SettingsKey['change']>, more: Partial<SettingsKey> = {}): SettingsKey {
  return { key: name, written: null, running: value, change, default: { kind: 'value', value }, ...more };
}

/// A project's slots. The engine gives them no least: with 0, of the project's agents only its architect runs.
function slots(written: string, running: string | null): SettingsKey {
  return key('slots', written, running, { kind: 'count' });
}

/// The accounts: `work`, in use, whose week and five hours the service named three minutes ago; `home`, which the
/// engine holds at its weekly limit; and `old`, whose token ends within a month and of whose usage nothing is known.
export function fixtureAccounts(): AccountsPage {
  const now = Date.UTC(2026, 10, 19, 12);
  const day = 24 * 60 * 60 * 1000;
  const hour = 60 * 60 * 1000;
  const unknown: AccountUsage = {
    windows: [],
    readAt: null,
    looking: false,
    lookedAt: null,
    failed: null,
    notRead: null,
    cannotRun: false,
  };
  const account = (
    name: string,
    addedDaysAgo: number,
    usage: AccountUsage = unknown,
    limited: AccountsPage['accounts'][number]['limited'] = null,
  ) => ({
    name,
    program: 'claude',
    added: now - addedDaysAgo * day,
    login: false,
    openToMoves: true,
    lasts: now - addedDaysAgo * day + 365 * day,
    limited,
    usage,
  });
  const work: AccountUsage = {
    windows: [
      { name: 'five_hour', utilization: 0.2, resets: now + 2 * hour, allowed: true, refused: false, lapses: false },
      { name: 'seven_day', utilization: 0.67, resets: now + 4 * day, allowed: true, refused: false, lapses: true },
    ],
    readAt: now - 3 * 60 * 1000,
    looking: false,
    lookedAt: null,
    failed: null,
    notRead: null,
    cannotRun: false,
  };
  const home: AccountUsage = {
    windows: [{ name: 'seven_day', utilization: 1, resets: now + 3 * hour, allowed: false, refused: true, lapses: true }],
    readAt: now - 2 * 60 * 1000,
    looking: false,
    lookedAt: null,
    failed: null,
    notRead: null,
    cannotRun: false,
  };
  return {
    now,
    accounts: [
      account('work', 40, work),
      account('home', 20, home, { resets: now + 3 * hour }),
      account('old', 350),
    ],
    inUse: 'work',
    movingOn: false,
    moves: [],
    programs: [
      {
        name: 'claude',
        adding: 'Run `claude setup-token` while the browser is signed in to that account, and paste the token it prints.',
        login: null,
        usageByToken: true,
        usageByLogin: true,
      },
    ],
    closed: null,
  };
}
