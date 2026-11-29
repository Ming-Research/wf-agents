// The pause of everything as the whole page reads it: whether it holds, and the works the owner let through it. The bar
// reads the engine once (`Engine.tsx`) and the `Shell` gives what it read to every part under it, so that the list of
// works, the System view and the item window say which works are let through from the one place the engine says it, and
// none reads it again for itself.

import { type ReactNode, createContext, useContext } from 'react';

import type { LetThrough } from './works-api';
import { workName } from './works/words';

export interface Everything {
  /// Whether the pause of everything holds, the owner's or the engine's.
  paused: boolean;
  /// The works let through it, in the order they were let through; none while it does not hold.
  letThrough: LetThrough[];
}

/// No pause of everything, and so none let through: what a part is given where no bar has told it.
const NOT_PAUSED: Everything = { paused: false, letThrough: [] };

const EverythingContext = createContext<Everything>(NOT_PAUSED);

/// Gives every part under it the pause of everything as the bar reads it.
export function EverythingProvider({ value, children }: { value: Everything; children: ReactNode }) {
  return <EverythingContext.Provider value={value}>{children}</EverythingContext.Provider>;
}

/// The pause of everything as the bar reads it.
export const useEverything = () => useContext(EverythingContext);

/// Whether the work is let through the pause that holds.
export const isLetThrough = (everything: Everything, work: number): boolean =>
  everything.paused && everything.letThrough.some((l) => l.work === work);

/// The word beside the state of a work let through the pause of everything, as the word Paused stands beside the state of
/// a work the owner paused.
export const LET_THROUGH = 'Let through';

/// What a work let through says on pointing at it.
export const LET_THROUGH_TITLE =
  'The owner let this work through the pause of everything: it goes on while the other works stay held, until Pause all clears it or Start all lifts the pause.';

/// The words that name the works let through, for the bar's state to say on pointing at it: `W3 Fix the list, W9 Add a view`.
export function letThroughNames(letThrough: LetThrough[]): string {
  return letThrough.map((l) => `${workName(l.work)} ${l.title}`).join(', ');
}
