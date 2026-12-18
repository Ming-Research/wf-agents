// Works to look at the works page by before the interface serves them, opened with `?fixtures` in the page's address
// (source.ts). Each work is told as what happened to it, step by step, and the rest of what the interface gives (its
// summary, its cells, its blocks with their versions, the contents) is worked out from that, so that the fixtures
// agree with themselves as the interface's would. Times are counted back from when the page loads them.
//
// The works, one for each item: one with a round under way; one waiting for the owner's answer to a question; one
// with a run at its limit of returns sent back; one with a cell at its limit of send-backs; one paused; one paused by
// the engine because a round failed; one merged; one cancelled after a let-go; one with a fault; and one long history, waiting at the merge for the owner, with a
// return sent back, tool calls and their results, a round with what it was told and returned, a run abandoned because
// the owner wrote an opinion for an earlier cell, a review's opinions sending the implementation round twice, and a
// write by the outside. The items belong to three projects, or to as many as the address asks for, as
// `?fixtures&projects=12` does, and one, added before items had projects, to none.

import type { Flow } from '../api';
import { talkOf, talkPageOf } from '../console/talk';
import { recordPartOf } from './record';
import { cell, flowOf, named, outlineOf, stateKeyOf, test, tested } from '../testing';
import type {
  Ask,
  Block,
  HaltPage,
  HaltRow,
  Cause,
  CellDetail,
  CellNow,
  CellState,
  Copies,
  DoingPage,
  Fill,
  Handed,
  Item,
  ItemHistory,
  Items,
  Now,
  Pauser,
  Projects,
  RecordAsked,
  RecordPart,
  Round,
  RoundPage,
  Run,
  Spent,
  Step,
  SystemPage,
  TalkAsked,
  TalkPage,
  ToldPage,
  Unmet,
  Version,
  VersionPage,
  Wait,
  WorkPage,
  Writer,
} from '../works-api';

const MINUTE = 60_000;

/// How many projects the fixtures' installation names, unless the page's address asks for another number of them.
const PROJECTS = 3;

/// The names of the fixtures' projects, as many as there are, in the order they are dealt works: these, then
/// `project-4` and on.
function namesOf(count: number): string[] {
  return Array.from({ length: count }, (_, i) => ['wf-agents', 'Whitefoot', 'example'][i] ?? `project-${i + 1}`);
}

/// The works dealt in turn to the projects other than `Whitefoot`.
const DEALT = [41, 42, 44, 46, 48, 50];

/// The project of each work's item, of `count` projects: none for the work with a fault in its records, whose item was
/// added before items had projects; with one project, that one; with more, three of `Whitefoot`, and the others dealt
/// in turn to `wf-agents`, `example` and the projects after them, so that from eight projects on some have no work.
function projectOf(work: number, count: number): string | null {
  if (work === 49) return null;
  const names = namesOf(count);
  if (count === 1) return names[0];
  if ([43, 45, 47].includes(work)) return names[1];
  const others = [names[0], ...names.slice(2)];
  return others[Math.max(0, DEALT.indexOf(work)) % others.length];
}

/// The flow the works run on: a plan, deep research when the plan asks for it, the implementation and its review, a
/// check with the latest main, and the merge, which waits for the owner's approval.
export const FLOW: Flow = flowOf(
  [
    cell('plan', {
      title: 'Plan',
      task: 'Write the plan from the request, and say whether it needs deep research.',
      watches: ['request', 'opinions_plan'],
      outputs: ['plan', 'needs_deep_research'],
    }),
    cell('deep_research', {
      title: 'Deep research',
      line: 'deep_research',
      task: 'Research what the plan leaves open, and write the solution.',
      when: [{ on: 'block', block: 'needs_deep_research', value: 'yes' }],
      watches: ['plan', 'opinions_deep_research'],
      outputs: ['solution'],
    }),
    cell('implement', {
      title: 'Implement',
      task: 'Implement the plan and the solution.\nAnswer what the review asked.',
      watches: ['plan', 'solution', 'opinions_implement'],
      outputs: ['code', 'answer_review'],
    }),
    cell('review', {
      title: 'Review the code',
      line: 'review',
      task: 'Review the code, and say whether you are content with it.',
      watches: ['code', 'answer_review'],
      outputs: ['opinions_implement', 'content'],
    }),
    cell('check', {
      title: 'Check with the latest main',
      kind: 'engine',
      line: null,
      task: null,
      act: 'check',
      effort: null,
      watches: ['code', 'main'],
      outputs: ['ci', 'opinions_implement'],
    }),
    cell('merge', {
      title: 'Merge',
      kind: 'engine',
      line: null,
      task: null,
      act: 'merge',
      effort: null,
      requires: tested(test('approved', 'The owner approved the merge', 'all', ['approval'])),
      watches: ['ci', 'content', 'approval'],
    }),
  ],
  {
    request: { people: true, shown: true },
    opinions_plan: { people: true },
    plan: {},
    needs_deep_research: { values: ['yes', 'no'] },
    solution: {},
    opinions_deep_research: { people: true },
    code: {},
    answer_review: {},
    opinions_implement: { people: true },
    content: { values: ['yes', 'no'] },
    main: { outside: 'main' },
    ci: { values: ['green', 'red'] },
    approval: { values: ['yes', 'no'], people: true },
  },
  'engineer',
);

/// What a round asks for, with the result its call came to, or none while it has none.
type AskSpec = Ask & { result?: string | null; after?: number };

/// A block a round hands in, with its content.
interface HandSpec {
  block: string;
  content: string;
  value?: string | null;
  /// Whether the run says the change matters; yes unless said.
  matters?: boolean;
}

interface RoundSpec {
  minutes?: number;
  usd?: number;
  asks?: AskSpec[];
  hands?: HandSpec[];
  /// Why what this round hands in is sent back.
  sentBack?: Unmet[];
  /// The round is under way.
  underWay?: boolean;
  /// Why the round failed, where it did: nothing came back.
  fails?: string;
}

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

function add(a: Spent, b: Spent): Spent {
  return {
    usdMicros: a.usdMicros + b.usdMicros,
    inputTokens: a.inputTokens + b.inputTokens,
    cacheWrittenTokens: a.cacheWrittenTokens + b.cacheWrittenTokens,
    unsplitTokens: a.unsplitTokens + b.unsplitTokens,
    cachedTokens: a.cachedTokens + b.cachedTokens,
    outputTokens: a.outputTokens + b.outputTokens,
    workingMs: a.workingMs + b.workingMs,
    rounds: a.rounds + b.rounds,
  };
}

type RunStep = Step & { kind: 'run' };

/// A work told as what happened to it.
class History {
  private place = 0;
  private runs = 0;
  private halts = 0;
  /// The lines a round has run on: each line's first round begins its one session.
  private readonly lines = new Set<string>();
  time: number;
  readonly steps: Step[] = [];
  readonly versions = new Map<string, Version[]>();
  readonly contents = new Map<string, string>();
  readonly rounds = new Map<string, RoundPage>();
  readonly haltPages = new Map<number, HaltPage>();
  /// What a round was told and returned, by its run and number, where it was kept.
  readonly told = new Map<string, ToldPage>();
  private readonly refused = new Map<Round, Unmet[]>();

  constructor(start: number) {
    this.time = start;
  }

  /// The next place, some minutes on.
  private next(minutes = 1): number {
    this.time += Math.round(minutes * MINUTE);
    this.place += 1;
    return this.place;
  }

  current(block: string): Version | undefined {
    const all = this.versions.get(block);
    return all?.[all.length - 1];
  }

  /// A new version of the block, numbered among its versions.
  private version(block: string, by: Writer, content: string, value: string | null, matters: boolean): Version {
    const was = this.current(block);
    const number = (this.versions.get(block)?.length ?? 0) + 1;
    const choice = FLOW.blocks.find((b) => b.name === block)?.values !== null;
    const changed = !was || (choice ? was.value !== value : matters);
    const v: Version = { at: this.place, number, time: this.time, by, meaning: changed ? number : was.meaning, value, saidTo: null, chars: content.length, empty: value === null && content.trim() === '' };
    this.versions.set(block, [...(this.versions.get(block) ?? []), v]);
    this.contents.set(`${block}/${v.number}`, content);
    return v;
  }

  /// A write of the block, a version of it; the owner's is a step of the work's history as well, and the outside's is
  /// none, as the engine gives a work's history.
  wrote(block: string, by: 'owner' | 'outside', content: string, value: string | null = null, minutes = 5) {
    const at = this.next(minutes);
    const v = this.version(block, { kind: by }, content, value, true);
    if (by === 'owner') {
      this.steps.push({ kind: 'wrote', at, time: this.time, block, by: { kind: by }, changed: v.meaning === v.number, value, chars: v.chars });
    }
  }

  did(kind: 'paused' | 'resumed' | 'cancelled', minutes = 5) {
    const at = this.next(minutes);
    const time = this.time;
    if (kind === 'paused') this.steps.push({ kind, at, time, by: 'owner', why: null });
    else if (kind === 'cancelled') this.steps.push({ kind, at, time, why: null });
    else this.steps.push({ kind, at, time });
  }

  /// The engine pauses the work for this reason, as it does in the moment a round fails.
  enginePaused(why: string) {
    const at = this.next(0);
    this.steps.push({ kind: 'paused', at, time: this.time, by: 'engine', why });
  }

  letGo(cellId: string, minutes = 5) {
    const at = this.next(minutes);
    this.steps.push({ kind: 'letGo', at, time: this.time, cell: cellId });
  }

  /// A run of the cell starts, for what its record does not know.
  start(cellId: string, minutes = 1): RunStep {
    const because = this.detail(cellId).needs;
    const at = this.next(minutes);
    const c = FLOW.cells.find((x) => x.id === cellId);
    if (!c) throw new Error(`no cell ${cellId}`);
    const basis = [...new Set([...named(c), ...c.outputs])].map((block) => ({
      block,
      version: this.current(block)?.number ?? null,
    }));
    this.runs += 1;
    const run: RunStep = {
      kind: 'run',
      run: this.runs,
      cell: cellId,
      at,
      time: this.time,
      because,
      basis,
      rounds: [],
      halts: [],
      end: null,
      spent: nothing(),
    };
    this.steps.push(run);
    return run;
  }

  round(run: RunStep, spec: RoundSpec = {}): Round {
    const before = run.rounds[run.rounds.length - 1];
    const refused = before ? this.refused.get(before) : undefined;
    const given: Round['given'] = !before
      ? { kind: 'task' }
      : before.back?.kind === 'failed'
        ? before.given
        : refused
        ? { kind: 'sentBack', unmet: refused }
        : before.back?.kind === 'asked'
          ? { kind: 'results', halts: run.halts.slice(-before.back.asks.length).map((h) => h.halt) }
          : { kind: 'task' };
    const minutes = spec.minutes ?? 3;
    const number = run.rounds.length + 1;
    const defined = FLOW.cells.find((c) => c.id === run.cell);
    const line = defined?.line ?? null;
    const begins = line !== null && !this.lines.has(line);
    if (line !== null) this.lines.add(line);
    // What was filled into the session: the parts it keeps where it begins, and each datum the cell is given that has
    // a version, with the task; the results of calls; why the round before was sent back.
    const data = (defined?.given ?? []).flatMap(({ block }): Fill[] => {
      const v = this.current(block);
      return v ? [{ kind: 'whole', block, version: v.number }] : [];
    });
    const fills: Fill[] =
      given.kind === 'results'
        ? [{ kind: 'results', halts: given.halts }]
        : given.kind === 'sentBack'
          ? [{ kind: 'sentBack', round: number - 1 }]
          : [...(begins ? [{ kind: 'part' as const, part: 'work' }, { kind: 'part' as const, part: 'outputs' }] : []), ...data, { kind: 'part', part: 'task' }];
    const round: Round = {
      number,
      began: this.time,
      ended: null,
      given,
      back: null,
      spent: null,
      context: null,
      compactions: 0,
      session: line === null ? null : { line, number: 0 },
      tries:
        line === null
          ? []
          : [{ attempt: 1, ran: { level: '2', model: 'claude-sonnet-5-5', effort: defined?.effort ?? null }, filled: [fills] }],
      missed: null,
      estimated: false,
      judged: { cost: null, time: null },
    };
    run.rounds.push(round);
    const results = given.kind === 'results' ? given.halts.map((h) => this.haltPages.get(h) as HaltPage) : [];
    this.rounds.set(`${run.run}/${round.number}`, { run: run.run, number: round.number, results, handed: [] });
    if (spec.underWay) return round;
    this.next(minutes);
    round.ended = this.time;
    const input = Math.round(14_000 + minutes * 3_100);
    // Nearly all of what a round sends and does not read from the cache it writes to it.
    const fresh = Math.round(input * 0.02);
    const cached = Math.round(input * 0.7);
    const output = Math.round(600 + minutes * 450);
    round.spent = {
      usdMicros: Math.round((spec.usd ?? (input * 3 + cached * 0.3 + output * 15) / 1_000_000) * 1_000_000),
      inputTokens: fresh,
      cacheWrittenTokens: input - fresh,
      unsplitTokens: 0,
      cachedTokens: cached,
      outputTokens: output,
      workingMs: minutes * MINUTE,
      rounds: 1,
    };
    round.context = input + cached;
    run.spent = add(run.spent, round.spent);
    if (spec.fails) {
      round.back = { kind: 'failed', why: spec.fails, failure: 'other', resets: null };
      this.enginePaused(spec.fails);
    } else if (spec.asks) {
      round.back = {
        kind: 'asked',
        asks: spec.asks.map((a): Ask =>
          a.kind === 'tool' ? { kind: 'tool', name: a.name, input: a.input } : { kind: 'question', who: a.who, question: a.question },
        ),
      };
      for (const ask of spec.asks) {
        this.halts += 1;
        const what: HaltRow['what'] =
          ask.kind === 'tool'
            ? { kind: 'tool', name: ask.name, input: ask.input }
            : { kind: 'question', who: ask.who, question: ask.question };
        const result = ask.result ?? null;
        const row: HaltRow = {
          halt: this.halts,
          what,
          made: this.time,
          done: result === null ? null : this.time + Math.round((ask.after ?? 0.2) * MINUTE),
          chars: result === null ? null : result.length,
          time: null,
          size: null,
        };
        run.halts.push(row);
        this.haltPages.set(row.halt, { halt: row.halt, what, result });
        if (row.done !== null) this.time = Math.max(this.time, row.done);
      }
    } else if (spec.hands) {
      const blocks: Handed[] = spec.hands.map((h) => ({
        block: h.block,
        matters: h.matters ?? true,
        value: h.value ?? null,
        chars: h.content.length,
      }));
      round.back = { kind: 'handedIn', blocks };
      const page = this.rounds.get(`${run.run}/${round.number}`) as RoundPage;
      page.handed = spec.hands.map((h) => ({ block: h.block, content: h.content }));
      if (spec.sentBack) this.refused.set(round, spec.sentBack);
    }
    return round;
  }

  /// The run rests at a halt the engine makes for it: the owner letting it go on at its limit.
  atLimit(run: RunStep, limit: HaltRow['what'] & { kind: 'atLimit' }) {
    this.halts += 1;
    const row: HaltRow = { halt: this.halts, what: limit, made: this.time, done: null, chars: null, time: null, size: null };
    run.halts.push(row);
    this.haltPages.set(row.halt, { halt: row.halt, what: limit, result: null });
    return row.halt;
  }

  /// The halt gets its result.
  answer(run: RunStep, halt: number, result: string, minutes = 10) {
    this.next(minutes);
    const row = run.halts.find((h) => h.halt === halt) as HaltRow;
    row.done = this.time;
    row.chars = result.length;
    this.haltPages.set(halt, { halt, what: row.what, result });
  }

  /// The run's last round met everything: it writes what that round handed in.
  finish(run: RunStep, minutes = 0.2) {
    const at = this.next(minutes);
    const last = run.rounds[run.rounds.length - 1];
    const handed = last.back?.kind === 'handedIn' ? last.back.blocks : [];
    const page = this.rounds.get(`${run.run}/${last.number}`) as RoundPage;
    const writes = handed.map((h) => {
      const content = page.handed.find((x) => x.block === h.block)?.content ?? '';
      this.version(h.block, { kind: 'run', run: run.run, cell: run.cell }, content, h.value, h.matters);
      return h;
    });
    run.end = { kind: 'finished', at, time: this.time, writes };
  }

  abandon(run: RunStep, minutes = 0.2) {
    const at = this.next(minutes);
    const last = run.rounds[run.rounds.length - 1];
    if (last && last.ended === null) last.ended = this.time;
    run.end = { kind: 'abandoned', at, time: this.time };
  }

  /// A run of one round that hands these in and finishes.
  ran(cellId: string, hands: HandSpec[], round: RoundSpec = {}): RunStep {
    const run = this.start(cellId);
    this.round(run, { ...round, hands });
    this.finish(run);
    return run;
  }

  /// The meaning a block had at the version of this number.
  private meaningAt(block: string, number: number | null): number | null {
    if (number === null) return null;
    return this.versions.get(block)?.find((v) => v.number === number)?.meaning ?? null;
  }

  private runsOf(cellId: string): RunStep[] {
    return this.steps.filter((s): s is RunStep => s.kind === 'run' && s.cell === cellId);
  }

  /// What the cell's record knows of each block it reads, and why it would run: as the walk works it out.
  detail(cellId: string): CellDetail {
    const c = FLOW.cells.find((x) => x.id === cellId);
    if (!c) throw new Error(`no cell ${cellId}`);
    const order = new Map(FLOW.cells.map((x, i) => [x.id, i]));
    const finished = this.runsOf(cellId).filter((r) => r.end?.kind === 'finished');
    const record = finished[finished.length - 1];
    const worked = named(c).map((block) => {
      const current = this.current(block)?.number ?? null;
      let known: number | null = null;
      if (record?.end?.kind === 'finished') {
        const at = record.end.at;
        known = record.end.writes.some((w) => w.block === block)
          ? (this.versions.get(block)?.find((v) => v.at === at)?.number ?? null)
          : (record.basis.find((b) => b.block === block)?.version ?? null);
      }
      const changed = record !== undefined && this.meaningAt(block, current) !== this.meaningAt(block, known);
      return { block, current, known, changed };
    });
    const needs: Cause[] = !record
      ? [{ kind: 'noRecord' }]
      : worked
          .filter((i) => i.changed)
          .map((i) => {
            const meaning = this.meaningAt(i.block, i.current);
            const by = this.versions.get(i.block)?.find((v) => v.number === meaning)?.by;
            const behind = by?.kind === 'run' && (order.get(by.cell) ?? 0) > (order.get(cellId) ?? 0);
            return { kind: 'changed', block: i.block, workedFrom: i.known, behind };
          });
    const inputs = worked.map(({ block, current, changed }) => ({ block, current, changed }));
    return { cell: cellId, needs, inputs };
  }

  /// The work as the interface would give it now, with who paused it and what the engine says it waits on the owner for.
  page(number: number, item: number, title: string, now: Now, o: { paused?: Pauser; waits?: Wait[] } = {}): WorkPage {
    const runs = this.steps.filter((s): s is RunStep => s.kind === 'run');
    const details = FLOW.cells.map((c) => this.detail(c.id));
    const cells: CellNow[] = FLOW.cells.map((c, i) => {
      const mine = this.runsOf(c.id);
      const finished = mine.filter((r) => r.end?.kind === 'finished');
      const record = finished[finished.length - 1];
      const open = mine.find((r) => r.end === null);
      const skipped = c.when.some((k) => k.on === 'block' && this.current(k.block)?.value !== k.value);
      const lastRound = open?.rounds[open.rounds.length - 1];
      let state: CellState = record ? (details[i].needs.length > 0 ? 'again' : 'done') : 'notYet';
      if (open) {
        state = lastRound && lastRound.ended === null ? 'running' : lastRound?.back?.kind === 'failed' ? 'failed' : 'resting';
      }
      if (skipped) state = 'skipped';
      return { cell: c.id, state, finished: finished.length, record: record?.run ?? null, open: open?.run ?? null };
    });
    const blocks: Block[] = [...this.versions.entries()]
      .sort(([a], [b]) => (a < b ? -1 : 1))
      .map(([name, versions]) => ({ name, versions }));
    // The cell it stands at, where what it does now names one; its item's level 2 is the level of its rounds, and of the
    // cell it stands at where an agent runs there, no line of the flow raising it.
    const standing =
      now.kind === 'round' || now.kind === 'next'
        ? now.cell
        : now.kind === 'waits' ||
            now.kind === 'stalled' ||
            now.kind === 'paused' ||
            now.kind === 'onHold' ||
            now.kind === 'outOfScope'
          ? now.at
          : null;
    const agentAt = FLOW.cells.find((c) => c.id === standing)?.kind === 'agent';
    const added = this.steps[0]?.time ?? this.time;
    return {
      summary: {
        number,
        item,
        flow: FLOW.name,
        added,
        paused: o.paused ?? null,
        now,
        state: stateKeyOf({ now, cells, waits: o.waits ?? [] }),
        cells,
        waits: o.waits ?? [],
        spent: runs.reduce((s, r) => add(s, r.spent), nothing()),
        last: this.steps.length > 0 ? this.time : null,
        bar: barOf(this.steps, this.time),
        sentBack: runs.reduce((n, r) => n + r.rounds.filter((x) => x.given.kind === 'sentBack').length, 0),
        level: '2',
        cellLevel: agentAt ? '2' : null,
      },
      title,
      level: '2',
      // How many projects there are is the build's to say (`build`), which gives the work its project.
      project: null,
      record: recordPartOf({ added, history: firstOf(title) }, this.steps).entries,
      dependencies: { on: [], by: [] },
      outline: outlineOf(FLOW),
      flow: FLOW,
      cells: details,
      blocks,
      steps: this.steps,
    };
  }
}


/// The item of a made-up work as it was added, at level 2 and depending on nothing, and changed since in nothing.
const firstOf = (title: string): ItemHistory => ({ first: { title, level: '2', dependsOn: [] }, changes: [] });

/// How many equal cells a work's bar is cut into, as the engine cuts it.
const BAR_CELLS = 96;

/// A made-up work's bar, by the engine's rule (`Summary.bar`) on what ran: a round of an agent's cell is a model's; a
/// round of an engine cell, and a tool's call from when it was made to when it was done, are the tools'; the one under
/// way is counted to `now`. What the work waited for between is made up as nothing that says, `.`.
function barOf(steps: Step[], now: number): string {
  const agent = new Set(FLOW.cells.filter((c) => c.kind === 'agent').map((c) => c.id));
  const stretches: [number, number, boolean][] = [];
  for (const s of steps) {
    if (s.kind !== 'run') continue;
    for (const r of s.rounds) stretches.push([r.began, Math.max(r.began, r.ended ?? now), agent.has(s.cell)]);
    for (const c of s.halts) if (c.what.kind === 'tool') stretches.push([c.made, Math.max(c.made, c.done ?? now), false]);
  }
  if (stretches.length === 0) return '';
  const from = Math.min(...stretches.map(([start]) => start));
  const until = Math.max(...stretches.map(([, end]) => end));
  const span = until - from;
  if (span <= 0) return '';
  const cells = Array.from({ length: BAR_CELLS }, () => [0, 0]);
  for (const [a, b, model] of stretches) {
    const [s, e] = [(a - from) * BAR_CELLS, (b - from) * BAR_CELLS];
    const first = Math.min(BAR_CELLS - 1, Math.floor(s / span));
    const last = Math.min(BAR_CELLS - 1, Math.floor(Math.max(0, e - BAR_CELLS) / span));
    for (let i = first; i <= last; i++) {
      const lo = span * i;
      cells[i][model ? 0 : 1] += Math.max(0, Math.min(e, lo + span) - Math.max(s, lo));
    }
  }
  return cells.map(([m, t]) => ((m + t) * 2 < span ? '.' : m >= t ? 'm' : 't')).join('');
}

/// The content of a plan, a solution or code, long enough to look like one.
function prose(head: string, lines: string[]): string {
  return [`# ${head}`, '', ...lines.map((l) => `- ${l}`)].join('\n');
}

const REQUEST_TEXT = (what: string) =>
  `${what}\n\nThe owner reads this page all day: keep it dense, and say plainly why the work is where it is.`;

/// The plan and the implementation of a small work, up to a review that is content.
function upToReview(h: History, what: string, deepResearch: boolean) {
  h.wrote('request', 'owner', REQUEST_TEXT(what));
  h.ran('plan', [
    { block: 'plan', content: prose('Plan', [what, 'Add the part to parts.tsx', 'Test it in happy-dom']) },
    { block: 'needs_deep_research', content: '', value: deepResearch ? 'yes' : 'no' },
  ]);
  if (deepResearch) h.ran('deep_research', [{ block: 'solution', content: prose('Solution', ['One table, sticky heads']) }]);
  h.ran('implement', [
    { block: 'code', content: 'commit 4be21c0: the change, with its tests' },
    { block: 'answer_review', content: 'Nothing to answer yet.' },
  ], { minutes: 9 });
}

/// The review sending the implementation round, `times` times, each with an opinion.
function goRound(h: History, times: number) {
  for (let i = 0; i < times; i += 1) {
    h.ran('review', [
      { block: 'opinions_implement', content: `Finding ${i + 1}: the totals are cut at narrow widths.` },
      { block: 'content', content: '', value: 'no' },
    ]);
    h.ran('implement', [
      { block: 'code', content: `commit ${(0x5a100 + i).toString(16)}: answers finding ${i + 1}` },
      { block: 'answer_review', content: `Finding ${i + 1}: fixed; the totals wrap.` },
    ], { minutes: 6 });
  }
}

interface Built {
  page: WorkPage;
  history: History;
}

/// What the plan's second round of the long history was told, and what came back of it: as a real round's, its closing
/// words are its structured return, which the interface gives once.
const PLAN_TOLD: ToldPage = {
  tries: [
    {
      message: [
        '# Plan (cell `plan`), round 2',
        '',
        '## Results of your calls',
        '',
        '- call 1, `read` `{"block":"request"}`: Show what each round of a work cost…',
        "- call 2, `read` `{\"path\":\"client/src/parts.tsx\"}`: // The page's parts…",
      ].join('\n'),
      cut: null,
      back: {
        kind: 'returned',
        text: null,
        structured: JSON.stringify(
          {
            asks: [],
            hands_in: [
              { block: 'needs_deep_research', content: '', value: 'yes' },
              { block: 'plan', content: '# Plan\n\n- A column of cost in the list\n- …', matters: true },
            ],
          },
          null,
          2,
        ),
        printed: [
          ['num_turns', 4],
          ['duration_ms', 118_000],
          ['modelUsage', 'claude-sonnet-5-5'],
          ['cache_creation_input_tokens', 21_400],
        ],
      },
      ran: { level: '2', model: 'claude-sonnet-5-5', effort: 'high' },
    },
  ],
  leftOut: 0,
};

function long(start: number): Built {
  const h = new History(start);
  h.wrote(
    'request',
    'owner',
    REQUEST_TEXT('Show what each round of a work cost, in dollars and tokens, on the works page.'),
  );
  // The plan reads the item through the engine's tool, then hands in.
  const plan = h.start('plan');
  h.round(plan, {
    minutes: 2,
    asks: [
      { kind: 'tool', name: 'read', input: '{"block":"request"}', result: 'Show what each round of a work cost…' },
      { kind: 'tool', name: 'read', input: '{"path":"client/src/parts.tsx"}', result: '// The page\'s parts, its own small design system…' },
    ],
  });
  const handed = h.round(plan, {
    hands: [
      {
        block: 'plan',
        content: prose('Plan', ['A column of cost in the list', 'Each round\'s cost in the step panel', 'Totals in the work\'s head']),
      },
      { block: 'needs_deep_research', content: '', value: 'yes' },
    ],
  });
  h.told.set(`${plan.run}/${handed.number}`, PLAN_TOLD);
  h.finish(plan);
  // The deep research hands in a block it may not write, and is sent back.
  const deep = h.start('deep_research');
  h.round(deep, {
    minutes: 4,
    hands: [
      { block: 'solution', content: prose('Solution', ['Dollars to the cent', 'Tokens in thousands']) },
      { block: 'code', content: 'a sketch of the column' },
    ],
    sentBack: [{ key: 'not_an_output', values: [{ name: 'block', value: 'code' }] }],
  });
  h.round(deep, { minutes: 2, hands: [{ block: 'solution', content: prose('Solution', ['Dollars to the cent', 'Tokens in thousands']) }] });
  h.finish(deep);
  // The implementation asks the owner a question, as a work recorded before the engine stopped making them did, and
  // rests at it...
  const first = h.start('implement');
  h.round(first, {
    minutes: 6,
    asks: [{ kind: 'tool', name: 'shell', input: 'npm run typecheck', result: 'Found 0 errors.' }],
  });
  h.round(first, {
    minutes: 1,
    asks: [{ kind: 'question', who: 'owner', question: 'Should the cached tokens be shown apart from the others?' }],
  });
  // ...meanwhile the owner writes an opinion for the plan, which runs again first: what it changes makes the
  // implementation's run stale, and it is abandoned.
  h.wrote('opinions_plan', 'owner', 'The plan must say where the totals of a whole item are shown too.', null, 20);
  h.ran('plan', [
    {
      block: 'plan',
      content: prose('Plan', ['A column of cost in the list', 'Each round\'s cost in the step panel', 'Totals in the work\'s head and the item\'s']),
    },
    { block: 'needs_deep_research', content: '', value: 'yes' },
  ]);
  h.abandon(first);
  h.ran('deep_research', [
    { block: 'solution', content: prose('Solution', ['Dollars to the cent', 'Tokens in thousands', 'The item\'s totals']), matters: false },
  ]);
  const impl = h.start('implement');
  h.round(impl, {
    minutes: 12,
    asks: [
      { kind: 'tool', name: 'shell', input: 'npm run lint', result: '0 problems' },
      { kind: 'tool', name: 'shell', input: 'npm run build', result: 'built in 1.9s' },
    ],
  });
  h.round(impl, {
    minutes: 3,
    hands: [
      { block: 'code', content: 'commit 7c3e1a9: the cost column and the step panel\'s cost' },
      { block: 'answer_review', content: 'Nothing to answer yet.' },
    ],
  });
  h.finish(impl);
  // The review sends the implementation round twice, then is content.
  goRound(h, 2);
  h.ran('review', [{ block: 'content', content: '', value: 'yes' }]);
  // The outside writes the latest main; the check takes it in.
  h.wrote('main', 'outside', 'main at 3f2a91c', null, 30);
  h.ran('check', [{ block: 'ci', content: 'The full CI passed with the latest main taken in.', value: 'green' }], {
    minutes: 14,
    usd: 0,
  });
  const approval: Wait = {
    key: 'write-approval',
    why: '`approval` keeps `test = approved` from holding.',
    ends: { kind: 'write', block: 'approval', value: 'yes' },
  };
  const page = h.page(
    41,
    141,
    'Show the cost of each round on the works page',
    {
      kind: 'waits',
      at: 'merge',
      on: [{ kind: 'precondition', test: 'approved', words: 'The owner approved the merge', by: [{ kind: 'owner' }] }],
    },
    { waits: [approval] },
  );
  return { page, history: h };
}

/// Every work of the fixtures, by its number, with what each item's works are, the items of `projects` projects.
function build(now: number, projects: number): { works: Map<number, Built>; items: Item[] } {
  const hours = (n: number) => now - n * 60 * MINUTE;
  const works = new Map<number, Built>();
  const items: Item[] = [];
  const keep = (built: Built) => {
    works.set(built.page.summary.number, built);
    const s = built.page.summary;
    built.page.project = projectOf(s.number, projects);
    const { title, level, project } = built.page;
    items.push({ number: s.item, title, level, project, added: s.added, dependsOn: [], mainDependent: null, work: s });
  };

  keep(long(hours(30)));

  {
    // A round under way.
    const h = new History(hours(1));
    h.wrote('request', 'owner', REQUEST_TEXT('Keep the panel\'s width when the page is loaded again.'));
    h.ran('plan', [
      { block: 'plan', content: prose('Plan', ['Keep the width in the browser']) },
      { block: 'needs_deep_research', content: '', value: 'no' },
    ]);
    const run = h.start('implement');
    h.round(run, { minutes: 7, asks: [{ kind: 'tool', name: 'shell', input: 'npm run typecheck', result: 'Found 0 errors.' }] });
    const r = h.round(run, { underWay: true });
    keep({ page: h.page(42, 142, 'Keep the panel\'s width', { kind: 'round', cell: 'implement', run: run.run, round: r.number, since: r.began }), history: h });
  }

  {
    // A run at its limit of calls made.
    const h = new History(hours(5));
    h.wrote('request', 'owner', REQUEST_TEXT('List the works of every item, those that wait for the owner first.'));
    const run = h.start('plan');
    h.round(run, {
      asks: [
        { kind: 'tool', name: 'read', input: '{"block":"request"}', result: 'List the works of every item…' },
        { kind: 'tool', name: 'read', input: '{"path":"client/src/works/WorkView.tsx"}', result: '// The works page…' },
      ],
    });
    h.round(run, {
      asks: [
        { kind: 'tool', name: 'read', input: '{"path":"client/src/works/placing.ts"}', result: '// Where a work stands…' },
        { kind: 'tool', name: 'read', input: '{"path":"client/src/works/words.ts"}', result: '// The words of the works page…' },
      ],
    });
    const limit = { kind: 'atLimit' as const, limit: { of: 'calls' as const, made: 4 } };
    const halt = h.atLimit(run, limit);
    const atLimit: Wait = {
      key: 'limit',
      why: "The cell's run made 4 calls, which is its limit.",
      ends: { kind: 'goOn', halt },
    };
    keep({
      page: h.page(
        43,
        143,
        'List every work',
        { kind: 'waits', at: 'plan', on: [{ kind: 'halt', halt, who: 'owner', what: limit }] },
        { waits: [atLimit] },
      ),
      history: h,
    });
  }

  {
    // A run at its limit of returns sent back.
    const h = new History(hours(8));
    h.wrote('request', 'owner', REQUEST_TEXT('Say a choice\'s values after its name.'));
    h.ran('plan', [
      { block: 'plan', content: prose('Plan', ['The values after the name, muted']) },
      { block: 'needs_deep_research', content: '', value: 'no' },
    ]);
    const run = h.start('implement');
    h.round(run, {
      hands: [{ block: 'code', content: 'commit 1a2b3c4' }, { block: 'code', content: 'commit 1a2b3c5' }],
      sentBack: [{ key: 'written_twice', values: [{ name: 'block', value: 'code' }] }],
    });
    h.round(run, {
      hands: [{ block: 'code', content: 'commit 1a2b3c6' }, { block: 'answer_review', content: 'x', value: 'done' }],
      sentBack: [{ key: 'not_a_choice', values: [{ name: 'block', value: 'answer_review' }] }],
    });
    h.round(run, { hands: [{ block: 'solution', content: 'a solution' }] });
    const limit = { kind: 'atLimit' as const, limit: { of: 'returns' as const, sentBack: 2 } };
    const halt = h.atLimit(run, limit);
    const atLimit: Wait = {
      key: 'limit',
      why: "The cell's run had 2 returns sent back, which is its limit.",
      ends: { kind: 'goOn', halt },
    };
    keep({
      page: h.page(
        44,
        144,
        'Say a choice\'s values',
        { kind: 'waits', at: 'implement', on: [{ kind: 'halt', halt, who: 'owner', what: limit }] },
        { waits: [atLimit] },
      ),
      history: h,
    });
  }

  {
    // A cell at its limit of send-backs.
    const h = new History(hours(12));
    upToReview(h, 'Draw the way back in the muted colour.', false);
    goRound(h, 3);
    h.ran('review', [{ block: 'opinions_implement', content: 'Finding 4: the arrow points the wrong way.' }, { block: 'content', content: '', value: 'no' }]);
    const limit: Wait = {
      key: 'limit',
      why: '`review` sent the cell back, 3 in a row, which is its limit.',
      ends: { kind: 'letGo', cell: 'implement' },
    };
    keep({
      page: h.page(
        45,
        145,
        'Draw the way back',
        { kind: 'waits', at: 'implement', on: [{ kind: 'limit', runs: 3, by: 'review' }] },
        { waits: [limit] },
      ),
      history: h,
    });
  }

  {
    // Paused.
    const h = new History(hours(20));
    h.wrote('request', 'owner', REQUEST_TEXT('Fold the panel away with Escape.'));
    h.ran('plan', [
      { block: 'plan', content: prose('Plan', ['Escape lets go of what is chosen']) },
      { block: 'needs_deep_research', content: '', value: 'no' },
    ]);
    h.did('paused', 30);
    h.did('resumed', 60);
    h.did('paused', 10);
    keep({
      page: h.page(
        46,
        146,
        'Fold the panel away',
        { kind: 'paused', ran: true, at: 'implement', by: 'owner', why: null },
        { paused: 'owner' },
      ),
      history: h,
    });
  }

  {
    // Paused by the engine: the implementation's round given the result of its tool failed, and is given again once
    // the owner lets the work on.
    const h = new History(hours(3));
    h.wrote('request', 'owner', REQUEST_TEXT('Say why a work is paused.'));
    h.ran('plan', [
      { block: 'plan', content: prose('Plan', ['The reason beside the pause']) },
      { block: 'needs_deep_research', content: '', value: 'no' },
    ]);
    const run = h.start('implement');
    h.round(run, { minutes: 5, asks: [{ kind: 'tool', name: 'shell', input: 'npm test', result: '212 passed' }] });
    const why = "The agent's program exited with status 1: the session could not be resumed.";
    h.round(run, { minutes: 0.5, usd: 0.01, fails: why });
    const paused: Wait = { key: 'pause', why: `The engine paused the work. ${why}`, ends: { kind: 'resume' } };
    keep({
      page: h.page(
        50,
        150,
        'Say why a work is paused',
        { kind: 'paused', ran: true, at: 'implement', by: 'engine', why },
        { paused: 'engine', waits: [paused] },
      ),
      history: h,
    });
  }

  {
    // Merged.
    const h = new History(hours(50));
    upToReview(h, 'Show a block\'s signs.', true);
    h.ran('review', [{ block: 'content', content: '', value: 'yes' }]);
    h.wrote('main', 'outside', 'main at 9e8d7c6', null, 20);
    h.ran('check', [{ block: 'ci', content: 'Passed.', value: 'green' }], { minutes: 12, usd: 0 });
    h.wrote('approval', 'owner', 'Approved.', 'yes', 40);
    h.ran('merge', [], { minutes: 1, usd: 0 });
    keep({ page: h.page(47, 147, 'Show a block\'s signs', { kind: 'merged', time: h.time }), history: h });
  }

  {
    // Cancelled, after a let-go at the limit of send-backs.
    const h = new History(hours(70));
    upToReview(h, 'Draw the chart in a canvas.', false);
    goRound(h, 3);
    h.ran('review', [{ block: 'opinions_implement', content: 'Finding 4: still slow.' }, { block: 'content', content: '', value: 'no' }]);
    h.letGo('implement', 120);
    const run = h.start('implement');
    h.round(run, { underWay: true });
    h.did('cancelled', 15);
    h.abandon(run);
    keep({ page: h.page(48, 148, 'Draw the chart in a canvas', { kind: 'cancelled', time: h.time }), history: h });
  }

  {
    // A fault in the records.
    const h = new History(hours(26));
    h.wrote('request', 'owner', REQUEST_TEXT('Read the flow again on a change.'));
    h.ran('plan', [
      { block: 'plan', content: prose('Plan', ['Read again on the event']) },
      { block: 'needs_deep_research', content: '', value: 'no' },
    ]);
    keep({ page: h.page(49, 149, 'Read the flow again', { kind: 'fault', words: 'Two entries of the work at place 3' }), history: h });
  }

  return { works, items };
}

/// The fixtures built, by how many projects they are of.
const built = new Map<number, ReturnType<typeof build>>();

function fixtures(projects = PROJECTS) {
  let made = built.get(projects);
  if (made === undefined) {
    made = build(Math.floor(Date.now() / MINUTE) * MINUTE, projects);
    built.set(projects, made);
  }
  return made;
}

function work(n: number, projects = PROJECTS): Built {
  const w = fixtures(projects).works.get(n);
  if (!w) throw new Error(`/api/v1/works/${n} answered 404: no such work`);
  return w;
}

/// The items, of `projects` projects.
export function fixtureItems(projects = PROJECTS): Items {
  return { items: fixtures(projects).items, outage: null };
}

/// The page asked for of the talk between the owner and the architect of the item of this number, of `projects`
/// projects: in the made-up works nothing was said in it.
export function fixtureTalk(item: number, projects = PROJECTS, asked: TalkAsked = {}): TalkPage {
  const found = fixtures(projects).items.find((i) => i.number === item);
  if (found === undefined) throw new Error(`/api/v1/items/${item}/talk answered 404: there is no item ${item}`);
  return talkPageOf(talkOf(item, found.title, found.project, []), asked);
}

/// The projects the fixtures' installation names, `projects` of them, in order of their names.
export function fixtureProjects(projects = PROJECTS): Projects {
  return { names: fixtureProjectNames(projects) };
}

/// The names of the fixtures' projects, `projects` of them, in order of their names.
export function fixtureProjectNames(projects = PROJECTS): string[] {
  return namesOf(projects).sort();
}

/// The copies of the database as they stand when all is well: the newest taken three hours ago and kept off the machine.
export function fixtureCopies(): Copies {
  const now = Date.now();
  const taken = now - 3 * 60 * 60 * 1000;
  return {
    state: { kind: 'ok' },
    now,
    lastTaken: taken,
    lastUploaded: taken + 60 * 1000,
    pending: 0,
    lastFailure: null,
  };
}

export function fixtureWork(n: number, projects = PROJECTS): WorkPage {
  return work(n, projects).page;
}

/// A page of the record of the item of the made-up work of this number, as the engine gives it.
export function fixtureRecord(n: number, projects = PROJECTS, asked: RecordAsked = {}): RecordPart {
  const { page } = work(n, projects);
  return recordPartOf({ added: page.summary.added, history: firstOf(page.title) }, page.steps, asked);
}

export function fixtureVersion(n: number, block: string, number: number): VersionPage {
  const content = work(n).history.contents.get(`${block}/${number}`);
  if (content === undefined) throw new Error(`no version ${number} of ${block}`);
  return { block, number, content };
}

export function fixtureRound(n: number, run: number, round: number): RoundPage {
  const page = work(n).history.rounds.get(`${run}/${round}`);
  if (!page) throw new Error(`no round ${round} of run ${run}`);
  return page;
}

export function fixtureTold(n: number, run: number, round: number): ToldPage {
  const history = work(n).history;
  if (!history.rounds.has(`${run}/${round}`)) throw new Error(`no round ${round} of run ${run}`);
  return history.told.get(`${run}/${round}`) ?? { tries: [], leftOut: 0 };
}

/// What the agent of a round under way was last seen doing; nothing for a round that ended.
export function fixtureDoing(n: number, run: number, round: number): DoingPage {
  const found = work(n).page.steps.find((s) => s.kind === 'run' && s.run === run);
  const r = found?.kind === 'run' ? found.rounds.find((x) => x.number === round) : undefined;
  if (!r) throw new Error(`no round ${round} of run ${run}`);
  if (r.ended !== null) return { doing: [] };
  return {
    doing: [
      { kind: 'tool', name: 'Read', on: 'client/src/sizes.ts' },
      { kind: 'said', text: 'The width is kept under the key the panel names; I will read it back as the page loads.' },
      { kind: 'tool', name: 'Edit', on: 'client/src/sizes.ts' },
      { kind: 'tool', name: 'Bash', on: 'npm run typecheck' },
    ],
  };
}

/// The system prompt a line's session began with.
export function fixtureSystem(n: number, line: string, session: number): SystemPage {
  work(n);
  return { line, session, text: `# How you work here\n\nYou are the ${line} of this work.` };
}

export function fixtureHalt(n: number, halt: number): HaltPage {
  const page = work(n).history.haltPages.get(halt);
  if (!page) throw new Error(`no halt ${halt}`);
  return page;
}

/// The runs of the long history, for the tests to find their parts by.
export function longHistory(): WorkPage {
  return fixtureWork(41);
}

/// A work that has run a long time, for the tests of a history read a part at a time, and no item of the fixtures:
/// the owner's request, then `runs` runs by turns of the plan, each after the owner's opinion for it, and of the
/// implementation, which calls a tool and hands in, every third of them started for the results of the call of the one
/// before it as well; the review runs after runs 3 and 120 alone; and the work is paused and let on again after every
/// tenth run. It waits at the merge for the owner's approval.
export function manyRuns(runs: number, now = Date.now()): WorkPage {
  const h = new History(now - runs * 30 * MINUTE);
  h.wrote('request', 'owner', REQUEST_TEXT('Keep the works page quick for a work that never ends.'));
  let call: number | null = null;
  for (let n = 1; n <= runs; n += 1) {
    if (n % 2 === 1) {
      h.wrote('opinions_plan', 'owner', `The plan must say what round ${n} changes.`, null, 2);
      h.ran('plan', [
        { block: 'plan', content: prose('Plan', [`Round ${n}`]) },
        { block: 'needs_deep_research', content: '', value: 'no' },
      ]);
    } else {
      const run = h.start('implement');
      if (n % 6 === 0 && call !== null) run.because.push({ kind: 'results', halts: [call] });
      h.round(run, { minutes: 3, asks: [{ kind: 'tool', name: 'shell', input: 'npm test', result: 'All passed.' }] });
      // default: a round that asked for a call made one.
      call = run.halts.at(-1)?.halt ?? call;
      h.round(run, {
        hands: [
          { block: 'code', content: `commit ${(0x7a000 + n).toString(16)}` },
          { block: 'answer_review', content: `Round ${n} answered.` },
        ],
      });
      h.finish(run);
    }
    if (n === 3 || n === 120) h.ran('review', [{ block: 'content', content: '', value: 'yes' }]);
    if (n % 10 === 0) {
      h.did('paused');
      h.did('resumed');
    }
  }
  return h.page(900, 990, 'Keep the works page quick', {
    kind: 'waits',
    at: 'merge',
    on: [{ kind: 'precondition', test: 'approved', words: 'The owner approved the merge', by: [{ kind: 'owner' }] }],
  });
}

export type { Run };
