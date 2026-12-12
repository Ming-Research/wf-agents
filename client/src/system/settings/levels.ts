// What the Levels section works out of the levels, the highest levels and the lines that run above their item: where each
// highest level stands, which radio the engine would refuse, and what the lines above their item run at. The levels are
// given in the engine's order (`SettingsPage.levels`), lowest first, and the page sorts nothing.

import { SETTINGS_LEVEL_WORDS as WORDS } from '../../works/words';
import type { RaisedLine } from '../api';

/// Where in the levels a highest level stands: the top level where the file leaves the key out (its value is empty), none
/// (-1) for a value that is no level of the file.
export function highestAt(value: string, levels: string[]): number {
  return value === '' ? levels.length - 1 : levels.indexOf(value);
}

/// Where the highest level an item may be at and the highest one round may run at stand now.
export interface Reach {
  items: number;
  rounds: number;
}

/// Why the radio of a level in the column of the items' highest level cannot be taken; none where it can. A level above
/// the rounds' highest is refused by the engine (an item at it could not run at its own level), as is one below the
/// level a new item starts at (`defaultAt`, none where it is not a level).
export function itemsOff(at: number, reach: Reach, defaultAt: number, levels: string[]): string | null {
  if (at > reach.rounds) return WORDS.noItemAbove(levels[reach.rounds], levels[at]);
  if (defaultAt >= 0 && at < defaultAt) return WORDS.noItemBelowDefault(levels[defaultAt]);
  return null;
}

/// Why the radio of a level in the column of the rounds' highest level cannot be taken; none where it can. A level below
/// the items' highest is refused by the engine.
export function roundsOff(at: number, reach: Reach, levels: string[]): string | null {
  return at < reach.items ? WORDS.noRoundsBelow(levels[reach.items]) : null;
}

/// Where a column's line of range stands in the row of a level: the first row from its middle down, the rows between
/// whole, the last from the top to its middle; none for the rows above the selected level, and for the first level where it
/// is the only one.
export function rangeOf(at: number, selected: number): 'first' | 'mid' | 'last' | null {
  if (selected < 1 || at > selected) return null;
  if (at === 0) return 'first';
  return at === selected ? 'last' : 'mid';
}

/// What the lines that run `above` levels above their item run at for an item at level `at`: the level they ask for, and
/// the level they get, none above the rounds' highest.
export function runsAt(at: number, above: number, reach: Reach, levels: string[]): { want: number; up: number } {
  const want = Math.min(at + above, levels.length - 1);
  return { want, up: Math.min(want, reach.rounds) };
}

/// The lines that run above their item, by how many levels above, the fewest first, each group with its lines' names in
/// the order given.
export function groupsOf(raised: RaisedLine[]): { above: number; lines: string[] }[] {
  const groups = new Map<number, string[]>();
  for (const r of raised) {
    const lines = groups.get(r.above);
    if (lines === undefined) groups.set(r.above, [r.line]);
    else lines.push(r.line);
  }
  return [...groups.entries()].sort((a, b) => a[0] - b[0]).map(([above, lines]) => ({ above, lines }));
}
