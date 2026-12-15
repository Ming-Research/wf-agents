// The pages of what grows with a work that the engine gives a page at a time, worked out of the whole as the engine
// works them out: a block's versions that hold something, a cell's words, one run in full, and a part of the work's
// history. Made-up data and the tests answer by these as the engine does. Pure.

import {
  type Block,
  byAPerson,
  type Earlier,
  type HaltRow,
  type RunPage,
  type Step,
  type StepsPart,
  TALK_PAGE,
  type Version,
  type VersionsPart,
  type WordsAsked,
  type WordsPart,
  type WorkPage,
} from '../works-api';
import { PART_RUNS } from './history-parts';
import type { SessionStep } from './placing';
import { PAGES_WORDS } from './words';

/// How many versions holding something a page of a block's earlier versions holds, as the engine gives them.
export const VERSIONS = 10;

/// The page of a block's versions that hold something, out of its versions in the order written: the latest `count`
/// numbered below `before`, or the latest of all, and how many that hold something come before them.
export function versionsPartOf(versions: Version[], before?: number, count = VERSIONS): VersionsPart {
  const holding = versions.filter((v) => !v.empty && (before === undefined || v.number < before));
  const from = Math.max(0, holding.length - count);
  return { versions: holding.slice(from), earlier: from };
}

/// Whether a version of a cell's words is a message of the item's conversation: a person's words that say something,
/// or the cell's reply, as the engine's one definition of a reply says.
export const isMessage = (v: Version): boolean => v.reply === true || (!v.empty && byAPerson(v.by));

/// The page of a cell's words, out of the block's versions in the order written and what each holds: its latest
/// messages among the versions numbered below `before`, at most `count` of them, how many messages the words hold, and
/// how many come before those given.
export function wordsPartOf(versions: Version[], content: (number: number) => string, asked: WordsAsked = {}): WordsPart {
  const all = versions.filter(isMessage);
  const below = all.filter((v) => asked.before === undefined || v.number < asked.before);
  // default: a page with no count asked for holds as many messages as a page of a talk.
  const count = asked.count ?? TALK_PAGE;
  const first = Math.max(0, below.length - count);
  return {
    versions: below.slice(first).map((version) => ({ version, content: content(version.number) })),
    messages: all.length,
    earlier: first,
  };
}

/// The new sessions each run began, by the run's number, as the engine gives them with each run (`RunPage`). A session
/// with an id of its own is begun by the run whose round is the first of its line in it, the line's sessions with ids
/// of their own up to it numbering it; one begun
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

/// One run of the work in full, out of the work's whole page, as the engine gives it: the run, the new sessions it
/// began, and each block it wrote with the versions of it the run wrote.
export function runPageOf(page: WorkPage, run: number): RunPage {
  const step = page.steps.find((s): s is Step & { kind: 'run' } => s.kind === 'run' && s.run === run);
  if (step === undefined) throw new Error(PAGES_WORDS.workHasNoRun(run));
  const blocks = page.blocks
    .map((b) => ({ name: b.name, versions: b.versions.filter((v) => v.by.kind === 'run' && v.by.run === run) }))
    .filter((b) => b.versions.length > 0);
  // default: a run that began no new session has none.
  return { run: step, sessions: sessionsBegun(page.steps).get(run) ?? [], blocks };
}

/// How many steps a part of a work's history holds at most, besides the runs still open its latest part holds from
/// before them, as the engine cuts it (`STEPS`).
const PART_STEPS = 4 * PART_RUNS;

type RunStep = Step & { kind: 'run' };

const isRun = (s: Step): s is RunStep => s.kind === 'run';

/// The part of the work's history before the place `before`, or its latest part where none is given, out of the work's
/// whole page, as the engine cuts it (crates/web/src/works.rs, `history`): the latest 50 runs and every other step from
/// the oldest of them on, at most 200 steps, and, in the latest part, each run still open from before them, at its
/// place; the versions its steps name, each block counted as the whole counts it; and what comes before it, with what
/// its rows read from before it.
export function partOf(page: WorkPage, before?: number): StepsPart {
  const all = page.steps;
  const below = before === undefined ? all.length : all.filter((s) => s.at < before).length;
  let from = 0;
  let runs = 0;
  for (let i = below - 1; i >= 0; i -= 1) {
    if (isRun(all[i])) runs += 1;
    if (runs === PART_RUNS) {
      from = i;
      break;
    }
  }
  from = Math.max(from, below - PART_STEPS);
  const held = before === undefined ? all.slice(0, from).filter((s) => isRun(s) && s.end === null) : [];
  const steps = [...held, ...all.slice(from, below)];
  const earlier: Earlier | null =
    from === 0
      ? null
      : {
          before: all[from].at,
          runs: all.slice(0, from).filter(isRun).length,
          sessions: all.slice(0, from).filter((s) => s.kind === 'session').length,
          began: beganBefore(all, steps),
          halts: haltsBefore(all, steps),
        };
  return { steps, blocks: blocksNamed(page, steps, new Map()), earlier };
}

/// The work's page as the engine gives it: of its history the latest part (`partOf`), and of its blocks the versions
/// the part names and those the page reads beside them: of each block its latest version and its latest that holds
/// something, the version the owner read of a section new to them, and every version of a cell's words the card does not
/// name.
export function latestPartOf(page: WorkPage): WorkPage {
  const part = partOf(page);
  const onCard = new Set(page.outline.card.flatMap((entry) => (typeof entry === 'string' ? [entry] : entry.data)));
  const words = new Set(
    page.outline.cells.flatMap((c) => (c.words !== null && !onCard.has(c.words.block) ? [c.words.block] : [])),
  );
  const also = new Map<string, Set<number>>();
  for (const block of page.blocks) {
    const numbers = new Set<number>();
    if (words.has(block.name)) block.versions.forEach((v) => numbers.add(v.number));
    const latest = block.versions.at(-1);
    if (latest !== undefined) numbers.add(latest.number);
    const holding = block.versions.findLast((v) => !v.empty);
    if (holding !== undefined) numbers.add(holding.number);
    also.set(block.name, numbers);
  }
  // default: `news` is an optional wire field: none when absent.
  for (const region of page.summary.news ?? []) {
    if (region.kind !== 'section' || region.read === null) continue;
    const read = region.read;
    const version = page.blocks.find((b) => b.name === region.block)?.versions.find((v) => v.at === read);
    if (version !== undefined) also.get(region.block)?.add(version.number);
  }
  const blocks = blocksNamed(page, part.steps, also).map((block) => ({
    ...block,
    // default: made-up data that says no lines of a block says none of its part.
    lines: page.blocks.find((b) => b.name === block.name)?.lines ?? null,
  }));
  return { ...page, steps: part.steps, blocks, earlier: part.earlier };
}

/// Of each cell with a run among `steps`, when its latest run before its first run among them began, out of every
/// step of the work, by the cell's name, where it has one.
function beganBefore(all: Step[], steps: Step[]): Record<string, number> {
  const first = new Map<string, number>();
  for (const s of steps) if (isRun(s) && !first.has(s.cell)) first.set(s.cell, s.at);
  const began: Record<string, number> = {};
  for (const [cell, at] of first) {
    const before = all.findLast((s): s is RunStep => isRun(s) && s.cell === cell && s.at < at);
    if (before !== undefined) began[cell] = before.time;
  }
  return began;
}

/// The calls the results that started the runs among `steps` came from that no run among them made, out of every run
/// of the work, in the order of their names, with no time or size against their lines, as the engine gives them.
function haltsBefore(all: Step[], steps: Step[]): HaltRow[] {
  const runs = steps.filter(isRun);
  const made = new Set(runs.flatMap((r) => r.halts.map((h) => h.halt)));
  const named = new Set(
    runs.flatMap((r) => r.because.flatMap((c) => (c.kind === 'results' ? c.halts.filter((h) => !made.has(h)) : []))),
  );
  return all
    .filter(isRun)
    .flatMap((r) => r.halts.filter((h) => named.has(h.halt)))
    .map((h) => ({ ...h, time: null, size: null }))
    .sort((a, b) => a.halt - b.halt);
}

/// Of each block of the work that `steps` or `also` name a version of, the versions they name and the versions their
/// meanings are from, with how many versions the block has, how many hold something, and the one cell that wrote
/// those, as the whole gives them; the steps name the version each run started from and the version each write wrote.
function blocksNamed(page: WorkPage, steps: Step[], also: Map<string, Set<number>>): Block[] {
  const named = new Map<string, Set<number>>([...also].map(([block, numbers]) => [block, new Set(numbers)]));
  const name = (block: string, number: number) => {
    // default: a block nothing named yet has no number named.
    const numbers = named.get(block) ?? new Set<number>();
    numbers.add(number);
    named.set(block, numbers);
  };
  for (const s of steps) {
    if (isRun(s)) {
      for (const basis of s.basis) if (basis.version !== null) name(basis.block, basis.version);
    } else if (s.kind === 'wrote') {
      const version = page.blocks.find((b) => b.name === s.block)?.versions.find((v) => v.at === s.at);
      if (version !== undefined) name(s.block, version.number);
    }
  }
  return page.blocks.flatMap((block): Block[] => {
    const numbers = named.get(block.name);
    if (numbers === undefined || numbers.size === 0) return [];
    // Each version named, and the version its meaning is from.
    for (const v of block.versions) if (numbers.has(v.number) && v.meaning !== null) numbers.add(v.meaning);
    const holding = block.versions.filter((v) => !v.empty);
    const cells = new Set(holding.map((v) => (v.by.kind === 'run' ? v.by.cell : null)));
    const writer = cells.size === 1 ? [...cells][0] : null;
    return [
      {
        name: block.name,
        count: block.versions.length,
        held: holding.length,
        writer,
        lines: null,
        versions: block.versions.filter((v) => numbers.has(v.number)),
      },
    ];
  });
}
