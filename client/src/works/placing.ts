// A work's history as the chart draws it, and the order of the list of works, worked out from the interface's JSON
// alone so that they can be tested without drawing.
//
// The history is the chain of what woke what: a datum written woke a cell, whose run wrote data that woke the next. Its
// columns are the cells of the version of its flow the work runs on, as its outline has them (`Outline`): in the order
// of the walk, then each cell a run names that the version has not. Its rows, in the order they happened, are the runs
// of the cells. A run's row names what woke it: of the writes among its causes, the one written last, by the name its
// row has on the flow's matrix, an answer of the owner's by the question it answered, with the owner's sign or the
// outside's where either wrote it, or the tool whose results came in, with the tool's mark; and after it each other
// write of the owner's that woke it, so that no act of the owner's that woke a run is lost from it. Where a run of
// another cell wrote what woke it, an arrow runs from the middle of that cell's column to the run's own column, back
// where that cell is the later. A pause, a resume, a cancel or a reopening of the work is a line between the runs it
// fell between, said with its time at the right; one before the first run is none. A write of the owner's or the
// outside's that woke no run, and an act of the owner's on a cell, is no row: the item's window holds what the owner
// did. A write of a run is no row: it is where the arrows of the rows of the runs it woke start. A new session of a
// line is no row: the run's Step says it. A run of a cell the outline has no column for keeps its row, in no column.
//
// A write woke a run where the run has a change of the block among its causes and the version of the block it started
// from has, as its meaning, the version the write wrote: the records name a run's cause by its block, and the run's
// basis names the version it started from, whose meaning names the version that last changed it.

import type { Watch } from '../api';
import type { CallRow, Item, Outline, Run, Step, Summary, WorkPage, Writer } from '../works-api';
import { type RunState } from './state-marks';
import {
  type Part,
  callWords,
  causeWords,
  plain,
  sentence,
  stateOf,
  stoppedAt,
  waitsItsTurn,
  writerWords,
} from './words';

/// A new session of a line, as a step.
export type SessionStep = Step & { kind: 'session' };

/// What a row names at its left: a datum, by the name its row has on the flow's matrix; a tool or a person whose
/// results came in; or an act on the work; with the mark after it: the owner's sign where the owner wrote it, answered
/// or acted, the outside's where the outside wrote it, the tool's mark of a tool, or none.
export interface Named {
  name: string;
  mark: 'people' | 'outside' | 'tools' | null;
}

export interface HistoryRow {
  /// Unique among the rows: the step's kind and place.
  key: string;
  /// The step's place among the steps.
  index: number;
  step: Step;
  /// What woke the run, named at its left; none of a line between runs.
  names: Named[];
  /// Of a line between runs, what was done to the work there; none of a run.
  divider: 'paused' | 'resumed' | 'cancelled' | 'merged outside' | 'reopened' | null;
  /// Of a run of a cell the flow has, its cell's column and how it ended or stands.
  run: { column: number; state: RunState; words: string } | null;
  /// Of a run woken by what a run of another cell the flow has wrote, that cell's column, where the arrow starts, and
  /// what its start says on the pointer's tip.
  from: { column: number; words: string } | null;
  /// What it is, in one line, said on pointing at its names: of a run, everything that woke it; else what was done.
  did: Part[];
}

/// The name a datum's row has on the flow's matrix where it runs `cell`: what the cell's `watches` names it by, a
/// group or itself; else a group a cell watches by its name, on whose row the matrix marks its watchers; else its own.
export function rowName(
  flow: { groups: Outline['groups']; cells: { watches: Watch[] }[] },
  block: string,
  cell?: { watches: Watch[] },
): string {
  const own = cell?.watches.find((w) => w.blocks.includes(block));
  if (own !== undefined) return own.name;
  const watched = (group: string) => flow.cells.some((c) => c.watches.some((w) => w.name === group));
  // default: a block that no watched group stands for is named by its own name.
  return flow.groups.find((g) => g.blocks.includes(block) && watched(g.name))?.name ?? block;
}

/// The mark of who wrote a version, after its name: the owner's sign, the outside's, or none of a run.
const signOf = (by: Writer): Named['mark'] =>
  by.kind === 'owner' ? 'people' : by.kind === 'outside' ? 'outside' : null;

/// A write, or the results of calls, that woke a run: when it came, what the row names it by and how its tip says it;
/// the cell whose run wrote it, with the run and the version; and whether the owner wrote it.
interface Waking {
  time: number;
  at: number;
  names: Named[];
  words: Part[];
  by: { cell: string; run: number; version: string } | null;
  owner: boolean;
}

/// What woke a run, the latest first: of each block among its causes, the write that gave the version it started from
/// its meaning (of a run its cell ran with no record, each block the cell watches that it started from a version of);
/// and the results of the calls its cell asked for, which came in as the last of them did.
function wakings(
  run: Run,
  page: Pick<WorkPage, 'outline' | 'blocks'>,
  calls: Map<number, CallRow>,
  answered: Map<number, { question: string; option: number }>,
): Waking[] {
  const cell = page.outline.cells.find((c) => c.id === run.cell);
  const versions = new Map(page.blocks.map((b) => [b.name, b.versions]));
  const changed = new Set(run.because.flatMap((c) => (c.kind === 'changed' ? [c.block] : [])));
  // default: a run whose cell the outline lacks has no watched blocks to name.
  const first = run.because.some((c) => c.kind === 'noRecord') ? (cell?.watches.flatMap((w) => w.blocks) ?? []) : [];
  const out: Waking[] = [];
  for (const block of new Set([...changed, ...first])) {
    // default: a block with no shown versions has none to name.
    const all = versions.get(block) ?? [];
    // default: a block the run did not start with a version has none.
    const started = run.basis.find((b) => b.block === block)?.version ?? null;
    // default: a block with no started version has no meaning to compare.
    const meaning = all.find((v) => v.number === started)?.meaning ?? null;
    const wrote = all.find((v) => v.number === meaning);
    const name = rowName(page.outline, block, cell);
    if (wrote === undefined) {
      // A change whose write the work does not show is named still, as the oldest, with no one who wrote it.
      if (changed.has(block)) {
        const names: Named[] = [{ name, mark: null }];
        out.push({ time: -Infinity, at: -1, names, words: [{ name: block }], by: null, owner: false });
      }
      continue;
    }
    const version = `${block} v${wrote.number}`;
    out.push({
      time: wrote.time,
      at: wrote.at,
      // default: a write that answers no question is named by its block.
      names: [{ name: answered.get(wrote.at)?.question ?? name, mark: signOf(wrote.by) }],
      words: [{ name: version }, ` from ${writerWords(wrote.by)}`],
      by: wrote.by.kind === 'run' ? { cell: wrote.by.cell, run: wrote.by.run, version } : null,
      owner: wrote.by.kind === 'owner',
    });
  }
  for (const cause of run.because) {
    if (cause.kind !== 'results') continue;
    // default: a call the page lacks gives no names.
    const made = cause.calls.flatMap((id) => calls.get(id) ?? []);
    const names = made.map((c): Named => {
      if (c.what.kind === 'tool') return { name: c.what.name, mark: 'tools' };
      if (c.what.kind === 'question') return { name: c.what.who, mark: 'people' };
      return { name: c.what.kind, mark: null };
    });
    out.push({
      // default: a call not done counts from the time it was made.
      time: Math.max(-Infinity, ...made.map((c) => c.done ?? c.made)),
      at: Infinity,
      names: names.filter((n, i) => names.findIndex((m) => m.name === n.name && m.mark === n.mark) === i),
      words: ['the results of ', made.map((c) => callWords(c.what)).join(' and ') || `calls ${cause.calls.join(', ')}`],
      by: null,
      owner: false,
    });
  }
  return out.sort((a, b) => b.time - a.time || b.at - a.at);
}

/// A run's row: what woke it, the latest and then each other write of the owner's made since the cell's run before,
/// each name once; the column of the cell whose run wrote the latest, where the outline has it and it is another than
/// the run's; and the run's own column and mark.
function runRow(
  run: Run,
  page: Pick<WorkPage, 'outline' | 'blocks' | 'summary'>,
  column: Map<string, number>,
  calls: Map<number, CallRow>,
  /// When the cell's run before this one began; none where this is its first.
  before: number | null,
  answered: Map<number, { question: string; option: number }>,
): Pick<HistoryRow, 'names' | 'divider' | 'run' | 'from' | 'did'> {
  const woke = wakings(run, page, calls, answered);
  const [latest, ...rest] = woke;
  const said = rest.filter((w) => w.owner && (before === null || w.time > before));
  // default: a run with no waking has no names.
  const all = [...(latest?.names ?? []), ...said.flatMap((w) => w.names)];
  const names = all.filter((n, i) => all.findIndex((m) => m.name === n.name && m.mark === n.mark) === i);
  const at = column.get(run.cell);
  const state = runState(run, page.summary);
  // default: a run with no waking has no cell it was woken from.
  const by = latest?.by ?? null;
  const fromAt = by === null ? undefined : column.get(by.cell);
  const why =
    woke.length > 0
      ? ['woken by ', ...woke.flatMap((w, i): Part[] => [...(i === 0 ? [] : ['; ']), ...w.words])]
      : [run.because.map((c) => causeWords(c)).join('; ')];
  return {
    names,
    divider: null,
    run: at === undefined ? null : { column: at, state, words: run.cell },
    from:
      by === null || fromAt === undefined || at === undefined || fromAt === at
        ? null
        : { column: fromAt, words: `${by.cell}: outputs ${by.version}` },
    did: at === undefined ? [{ name: run.cell }, ', which the outline does not have · ', ...why] : why,
  };
}

/// The new sessions each run began, by the run's number. A session with an id of its own is begun by the run whose
/// round is the first of its line in it, the line's sessions with ids of their own up to it numbering it; one begun
/// again under its id, or compacted, by the run whose round of its line was under way as it was recorded, the latest to
/// begin by then. A session whose first round has not begun is with no run yet.
export function sessionsBegun(steps: Step[]): Map<number, SessionStep[]> {
  const runs = steps.filter((s): s is Step & { kind: 'run' } => s.kind === 'run');
  const rounds = runs.flatMap((run) => run.rounds.map((round) => ({ run: run.run, round })));
  const begun = new Map<number, SessionStep[]>();
  const counted = new Map<string, number>();
  for (const step of steps) {
    if (step.kind !== 'session') continue;
    const onLine = rounds.filter((r) => r.round.session?.line === step.line);
    let by: number | undefined;
    if (step.why.kind === 'lost' || step.why.kind === 'compacted') {
      by = onLine.filter((r) => r.round.began <= step.time).sort((a, b) => b.round.began - a.round.began)[0]?.run;
    } else {
      // default: the first session of a line is the first, number 1.
      const number = (counted.get(step.line) ?? 0) + 1;
      counted.set(step.line, number);
      by = onLine.find((r) => r.round.session?.number === number)?.run;
    }
    // default: the first session a run begins has none before it.
    if (by !== undefined) begun.set(by, [...(begun.get(by) ?? []), step]);
  }
  return begun;
}

/// How a run ended or stands, in the console's strip's states: it finished; it was abandoned, and its cell runs again;
/// the work is stopped at its cell; a round of it runs, or it waits for a call or an act carried out for it; its next
/// round is its last again, that round having failed or what it returned being sent back, as the engine says of its
/// cell; or else it is at rest between two rounds. A run still open of a work that waits its turn, at rest or waiting
/// for a call, waits its turn. A run still open stands as the engine says its cell stands, and is
/// not read again from what its last round came back as.
export function runState(run: Run, summary: Pick<Summary, 'state' | 'now' | 'cells' | 'waits'>): RunState {
  const end = run.end;
  if (end?.kind === 'abandoned') return 'again';
  if (end?.kind === 'finished') return 'handedIn';
  if (stoppedAt(summary) === run.cell) return 'stopped';
  const now = summary.cells.find((c) => c.cell === run.cell && c.open === run.run)?.state;
  if (now === 'running') return 'running';
  if (now === 'failed') return 'failed';
  if (waitsItsTurn(summary)) return 'queued';
  return now === 'calling' ? 'waiting' : 'atRest';
}

/// The run the item's window's Step shows where no row of the history is chosen: the run whose round is under way,
/// else the work's latest run, whatever cell the work stands at now; none where nothing has run yet.
export function standingRun(page: Pick<WorkPage, 'summary' | 'steps'>): number | null {
  const now = page.summary.now;
  if (now.kind === 'round') return now.run;
  let run: number | null = null;
  for (const s of page.steps) if (s.kind === 'run') run = s.run;
  return run;
}

/// The question each answer of the owner's was written for, by the place of the write: the owner's latest answer to
/// each question that has one, which the engine writes into the questions of the question's cell as it takes it, the
/// first write after it. An earlier answer the page is not given, and its write is named as any other.
function answers(page: Pick<WorkPage, 'steps' | 'questions'>): Map<number, { question: string; option: number }> {
  const out = new Map<number, { question: string; option: number }>();
  // default: `questions` is a field the wire leaves out where the engine gives none.
  for (const q of page.questions ?? []) {
    const answer = q.answer;
    if (answer === null) continue;
    const write = page.steps.find((s) => s.kind === 'wrote' && s.at > answer.at);
    if (write !== undefined) out.set(write.at, { question: q.name, option: answer.option });
  }
  return out;
}

/// A line between runs, where the work was paused, let on again, cancelled, merged outside the engine or reopened, and
/// what was done there.
const divide = (
  divider: NonNullable<HistoryRow['divider']>,
  did: Part[],
): Pick<HistoryRow, 'names' | 'divider' | 'run' | 'from' | 'did'> => ({ names: [], divider, run: null, from: null, did });

/// The rows of the history, in the order the steps happened.
export function placeSteps(page: Pick<WorkPage, 'steps' | 'outline' | 'blocks' | 'summary' | 'questions'>): HistoryRow[] {
  const { steps, outline } = page;
  const column = new Map(outline.cells.map((c, i) => [c.id, i]));
  const calls = new Map(steps.flatMap((s) => (s.kind === 'run' ? s.calls.map((c) => [c.call, c] as const) : [])));
  const answered = answers(page);
  // When each cell's latest run so far began.
  const began = new Map<string, number>();
  // A step's row, or none where it is no row.
  const rowOf = (step: Step): Pick<HistoryRow, 'names' | 'divider' | 'run' | 'from' | 'did'> | null => {
    switch (step.kind) {
      case 'run': {
        // default: the first run of a cell has no earlier run.
        const row = runRow(step, page, column, calls, began.get(step.cell) ?? null, answered);
        began.set(step.cell, step.time);
        return row;
      }
      case 'paused':
        return divide(
          'paused',
          step.by === 'owner'
            ? ['paused by the owner']
            // default: an engine that pauses with no reason says it gave none.
            : [`the engine paused: ${plain(sentence(step.why ?? 'it gave no reason'))}`],
        );
      case 'resumed':
        return divide('resumed', ['let on again']);
      case 'cancelled':
        return divide('cancelled', [step.why ? `cancelled: ${step.why}` : 'cancelled']);
      case 'mergedOutside':
        return divide('merged outside', [step.why ? `merged outside the engine: ${step.why}` : 'merged outside the engine']);
      case 'reopened':
        return divide('reopened', [`reopened: ${step.why}`]);
      case 'wrote':
      case 'letGo':
      case 'session':
        return null;
    }
  };
  const rows: HistoryRow[] = [];
  steps.forEach((step, index) => {
    const row = rowOf(step);
    if (row === null) return;
    // A line before the first run divides nothing: a work is added paused, and let on to begin. The end as merged
    // outside the engine is the exception: it is the one record of how an item done in a session ended, as such an item
    // may never have run, and no later line takes it back.
    if (row.divider !== null && row.divider !== 'merged outside' && !rows.some((r) => r.divider === null)) return;
    rows.push({ key: `${step.kind}:${step.at}`, index, step, ...row });
  });
  return rows;
}

export interface ListedWork {
  item: Item;
  work: Summary;
}

/// What the list of works can be ordered by, each a column of it: the item's number, its title, the work's state, the
/// level its rounds run at and the level of its cell, what it cost, how long its rounds were under way, and when
/// something last happened to it.
export type OrderBy = 'item' | 'title' | 'state' | 'level' | 'cellLevel' | 'cost' | 'time' | 'last';

/// Which way an order runs: its smallest value first, or its largest.
export type Way = 'ascending' | 'descending';

/// Which way a column orders the list at the first press: the item's number, what was spent and when, the largest
/// first, the levels the highest first; the title from A to Z, and the states in their order (`stateRank`).
export const FIRST_WAY: Record<OrderBy, Way> = {
  item: 'descending',
  title: 'ascending',
  state: 'ascending',
  level: 'descending',
  cellLevel: 'descending',
  cost: 'descending',
  time: 'descending',
  last: 'descending',
};

/// An order of the list: by a column, the way its first press gives, or turned by a second.
export interface Order {
  by: OrderBy;
  turned: boolean;
}

/// The list's order until the owner picks another: what happened last first.
export const LAST_FIRST: Order = { by: 'last', turned: false };

/// The way an order runs.
export const wayOf = (order: Order): Way =>
  (FIRST_WAY[order.by] === 'ascending') !== order.turned ? 'ascending' : 'descending';

/// Where a work's state stands in the order of states: waiting for the owner, halted, running, waiting for another,
/// paused, not started, merged, cancelled.
function stateRank(work: Summary): number {
  const { tone, which } = stateOf(work);
  if (tone === 'owner') return 0;
  if (tone === 'failed') return 1;
  if (tone === 'running') return 2;
  if (tone === 'done') return 6;
  if (which === 'cancelled') return 7;
  if (which === 'notStarted') return 5;
  if (which === 'paused') return 4;
  return 3;
}

/// A level as the engine orders the levels: by number where it is one, by name otherwise, a name below every number;
/// none where the engine gives none.
function levelOf(level: string | null | undefined): number | string | null {
  if (level === null || level === undefined) return null;
  return /^\d+$/.test(level) ? Number(level) : level;
}

/// What a work is ordered by in a column: none where it has no value there, a work with no level or one whose records
/// the engine could not read, which has no cost and no time; a work to which nothing has happened yet is the oldest.
function keyOf({ item, work }: ListedWork, by: OrderBy): number | string | null {
  switch (by) {
    case 'item':
      return item.number;
    case 'title':
      return item.title;
    case 'state':
      return stateRank(work);
    case 'level':
      return levelOf(work.level);
    case 'cellLevel':
      return levelOf(work.cellLevel);
    case 'cost':
      return work.unread === true ? null : work.spent.usdMicros;
    case 'time':
      return work.unread === true ? null : work.spent.workingMs;
    case 'last':
      // default: a work nothing has happened to is the oldest, as the comment says.
      return work.last ?? 0;
  }
}

/// Two keys, the smaller first: numbers by their size, words alphabetically, a word below a number.
function compareKeys(a: number | string, b: number | string): number {
  if (typeof a === 'number' && typeof b === 'number') return a - b;
  if (typeof a === 'string' && typeof b === 'string') return a.localeCompare(b);
  return typeof a === 'string' ? -1 : 1;
}

/// The work of every item, in this order: works with no value in its column last, whichever way it runs, and works of
/// one value as the list's first order has them, what happened last first. Nothing of a work's state orders it but
/// the column of states.
export function orderWorks(items: Item[], order: Order = LAST_FIRST): ListedWork[] {
  const sign = wayOf(order) === 'ascending' ? 1 : -1;
  const latest = (a: ListedWork, b: ListedWork) =>
    // default: a work nothing has happened to is the oldest, as the comment says.
    (b.work.last ?? 0) - (a.work.last ?? 0) || b.item.number - a.item.number;
  return items
    .map((item) => ({ item, work: item.work }))
    .sort((a, b) => {
      const [x, y] = [keyOf(a, order.by), keyOf(b, order.by)];
      if (x === null || y === null) return x === y ? latest(a, b) : x === null ? 1 : -1;
      return sign * compareKeys(x, y) || latest(a, b);
    });
}
