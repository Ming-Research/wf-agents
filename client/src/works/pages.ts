// The pages of what grows with a work that the engine gives a page at a time, worked out of the whole as the engine
// works them out: a block's versions that hold something, a cell's words, and one run in full. Made-up data and the
// tests answer by these as the engine does. Pure.

import {
  type RunPage,
  type Step,
  TALK_PAGE,
  type Version,
  type VersionsPart,
  type WordsAsked,
  type WordsPart,
  type WorkPage,
} from '../works-api';
import type { SessionStep } from './placing';

/// How many versions holding something a page of a block's earlier versions holds, as the engine gives them.
export const VERSIONS = 10;

/// The page of a block's versions that hold something, out of its versions in the order written: the latest `count`
/// numbered below `before`, or the latest of all, and how many that hold something come before them.
export function versionsPartOf(versions: Version[], before?: number, count = VERSIONS): VersionsPart {
  const holding = versions.filter((v) => !v.empty && (before === undefined || v.number < before));
  const from = Math.max(0, holding.length - count);
  return { versions: holding.slice(from), earlier: from };
}

/// Whether a version of a cell's words is a message of the item's conversation: the owner's words that say something,
/// or the cell's reply, as the engine's one definition of a reply says.
export const isMessage = (v: Version): boolean => v.reply === true || (!v.empty && v.by.kind === 'owner');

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
  if (step === undefined) throw new Error(`The work has no run ${run}`);
  const blocks = page.blocks
    .map((b) => ({ name: b.name, versions: b.versions.filter((v) => v.by.kind === 'run' && v.by.run === run) }))
    .filter((b) => b.versions.length > 0);
  // default: a run that began no new session has none.
  return { run: step, sessions: sessionsBegun(page.steps).get(run) ?? [], blocks };
}
