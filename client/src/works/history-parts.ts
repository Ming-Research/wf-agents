// A work's history read a part at a time, as the engine gives it (crates/web/src/works.rs, `Cut`): the work's page
// holds its latest part, the latest 50 runs and every other step from the oldest of them on, with each run still open
// from before them; and each part before it, the 50 runs before a place, is read by its own route (`StepsPart`) as the
// owner asks for it. The parts read are drawn as one page. Pure.

import type { Block, Earlier, HaltRow, Step, StepsPart, WorkPage } from '../works-api';

/// How many runs a part of a work's history holds, as the engine cuts it (`RUNS`): as many as the history chart draws
/// at first, and as many more as a press reads.
export const PART_RUNS = 50;

/// The work's page with the parts before its latest that were read, `before`, the part right before the latest first:
/// its steps each once, in the order of their places, the latest read of a step winning; each block's versions each
/// once, the latest read of one winning, with what the latest part says the block counts; and what comes before the
/// oldest part read, with what the rows of every part read read from before it: when each cell ran before its first
/// run read, as the oldest part with a run of it says, and every call each names. It rests on a cell having one open run
/// at a time, as the walk starts a cell's run only once its run before has ended: a run still open that the latest part
/// holds at an old place then has no later run of its cell among the parts read, and is its cell's latest run there.
/// The verdicts on its lots are joined as its steps are: each part gives those whose places lie in it.
export function joinParts(latest: WorkPage, before: readonly StepsPart[]): WorkPage {
  if (before.length === 0) return latest;
  // Oldest first, so that a later read of a step or a version takes the place of an earlier one.
  const read = [...before].reverse();
  const steps = new Map<number, Step>();
  for (const part of [...read.map((p) => p.steps), latest.steps]) for (const step of part) steps.set(step.at, step);
  const blocks = new Map<string, Block>();
  for (const part of [...read.map((p) => p.blocks), latest.blocks]) {
    for (const block of part) {
      // default: a block no part read before holds has no version from them.
      const versions = new Map((blocks.get(block.name)?.versions ?? []).map((v) => [v.number, v]));
      for (const version of block.versions) versions.set(version.number, version);
      blocks.set(block.name, { ...block, versions: [...versions.values()].sort((a, b) => a.number - b.number) });
    }
  }
  // default: a page with no part before it read says nothing comes before it.
  const oldest = before.at(-1)?.earlier ?? null;
  let earlier: Earlier | null = null;
  if (oldest !== null) {
    const began: Record<string, number> = {};
    const halts = new Map<number, HaltRow>();
    // Of each cell, the oldest part with a run of it says when it ran before, or that it did not: its first run read is
    // in that part. Oldest first.
    const decided = new Set<string>();
    for (const part of [...read, latest]) {
      // default: a page of the whole history has nothing before it, so it says nothing of what came before.
      const said = part.earlier ?? null;
      for (const step of part.steps) {
        if (step.kind !== 'run' || decided.has(step.cell)) continue;
        decided.add(step.cell);
        const at = said?.began[step.cell];
        if (at !== undefined) began[step.cell] = at;
      }
      // default: a part nothing comes before names no call made before it.
      for (const halt of said?.halts ?? []) halts.set(halt.halt, halt);
    }
    earlier = { ...oldest, began, halts: [...halts.values()].sort((a, b) => a.halt - b.halt) };
  }
  // Each verdict is in one part of the history, the latest first in each part: the parts read give each once.
  // default: a part from an engine that does not give verdicts holds none.
  const lots = [...latest.lots ?? [], ...before.flatMap((part) => part.lots ?? [])].sort((a, b) => b.at - a.at);
  return {
    ...latest,
    lots,
    steps: [...steps.values()].sort((a, b) => a.at - b.at),
    blocks: [...blocks.values()].sort((a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0)),
    earlier,
  };
}

/// The parts before the latest read, by their positions in `before`, that hold a run still open as they were read that
/// the latest part does not hold: every run still open is in the latest part, so such a run has ended since, and its
/// part is read again, that no run stays drawn open after it ended.
export function staleParts(latest: WorkPage, before: readonly StepsPart[]): number[] {
  const held = new Set(latest.steps.flatMap((s) => (s.kind === 'run' ? [s.run] : [])));
  return before.flatMap((part, i) =>
    part.steps.some((s) => s.kind === 'run' && s.end === null && !held.has(s.run)) ? [i] : [],
  );
}

/// How many runs came before the parts read that the page does not draw: those before the oldest part read, less the
/// runs still open from before it that the latest part holds; none where nothing comes before.
export function earlierRuns(page: WorkPage): number {
  // default: a page of the whole history, or of a part nothing comes before, has no runs before it.
  const earlier = page.earlier ?? null;
  if (earlier === null) return 0;
  const drawn = page.steps.filter((s) => s.kind === 'run' && s.at < earlier.before).length;
  return Math.max(0, earlier.runs - drawn);
}
