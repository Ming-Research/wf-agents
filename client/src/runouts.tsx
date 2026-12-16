// The usage windows that run out before they reset, as the items the bar reads give them, once for the whole page
// (`RunoutsProvider`, in the `Shell`): the Settings view marks the row of an account by them, and the browser's
// notification tells of each as it comes (`notify.ts`), both from the one list the engine gives.

import { type ReactNode, createContext, useContext } from 'react';

import type { Runout } from './works-api';

/// No window runs out.
const NONE: readonly Runout[] = [];

const RunoutsContext = createContext<readonly Runout[]>(NONE);

/// Gives every part under it the windows that run out before they reset, as the items last read say them.
export function RunoutsProvider({ runouts, children }: { runouts: readonly Runout[] | undefined; children: ReactNode }) {
  // default: before the items are read, where reading them failed, or where a page's own made-up items leave the list out,
  // no window is said to run out.
  return <RunoutsContext.Provider value={runouts ?? NONE}>{children}</RunoutsContext.Provider>;
}

/// The usage windows that run out before they reset, as the items last read say them.
export const useRunouts = () => useContext(RunoutsContext);
